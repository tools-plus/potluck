# The API between the Potluck app and Potluck Cloud

This is everything the Potluck app may ask of Potluck Cloud, the optional paid service, and what
it gets back. The app's code for Potluck Cloud is written against this page.

The admin site's own routes (`/api/admin/...`) are not part of this contract.

## The basics

**Address.** Everything is under `https://<server>/api`. The transcription and notes routes sit
under `/api/v1` and are shaped like OpenAI's, so `https://<server>/api/v1` works as the base address
of an OpenAI-compatible client.

**Signing each request.** Every route except the two that sign in takes the device's token:

```
Authorization: Bearer pc_...
```

**Bodies.** Requests and answers are JSON in UTF-8, except the audio upload (a form) and the notes
stream (server-sent events).

**Times** are ISO 8601 in UTC, for example `2026-12-31T10:15:02.120000Z`. The fraction of a second
is left out when it is zero, and the zone can be written `Z` or `+00:00`, so the app reads them
with a proper date parser and not by their length.

**Money** is in micros: millionths of a rupee, as whole numbers. ₹1 is `1000000`. The app divides
for display and never does arithmetic in rupees with fractions. The currency is always `INR`.

**Free allowance** is counted in two units of its own, apart from money: `stt_seconds` (seconds of
audio) and `notes_tokens` (tokens sent plus tokens written).

### Errors

Every refusal has the same shape, with a status that fits it:

```json
{"detail": {"error": "no_funds", "message": "Your free allowance is used up and your wallet does not cover this."}}
```

- `error` is for the app to act on. The codes are listed with each route and gathered in
  [Every error](#every-error).
- `message` is written for the person and can be shown as it is.
- A 429 also carries a `Retry-After` header: the seconds to wait.

One exception: a request whose JSON has a field missing or of the wrong type is refused by the
framework with a 422 whose `detail` is a list, not an object. The app never sends such a request
when it follows this page, so it can treat a `detail` that is not an object as a fault of its own.

Two errors can come from any signed route:

| Status | `error` | Meaning | What the app does |
|---|---|---|---|
| 401 | `signed_out` | No token, or one that has been ended. | Forgets the token and asks the person to sign in. |
| 403 | `blocked` | The account has been blocked by an admin. | Shows the message. Signing in again does not help. |

### Two headers on work that costs money

The transcription and notes requests take two headers of the app's own:

| Header | What it is |
|---|---|
| `Idempotency-Key` | The app's name for this one request, up to 200 characters. See [Sending a request again](#sending-a-request-again). |
| `X-Recording-Id` | The app's own id for the recording the request belongs to, up to 200 characters. Usage is shown per recording by it. Leave it out for work that belongs to no recording. |

The recording id is the only thing about a recording the server keeps. Audio, transcripts, messages
and notes are passed to the model and back, and are neither stored nor logged.

## Signing in

There are no passwords and no separate sign-up. An email and a one-time code give a token for that
computer; a new email becomes an account when its first code is checked.

### `POST /api/auth/code`

Emails a six-digit code. Not signed.

```json
{"email": "ana@example.com"}
```

Answers 200:

```json
{"expires_in": 600, "retry_in": 60}
```

`expires_in` is how long the code works, in seconds. `retry_in` is how long before another code can
be asked for, for a "send again" button.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `bad_email` | Not an email address. |
| 403 | `domain_blocked` | A new email from a service that is not accepted. |
| 429 | `too_soon` | A code was sent less than `retry_in` seconds ago. |
| 429 | `too_many` | Too many codes for this email or from this address in the hour. |
| 503 | `email_failed` | The code could not be sent. Nothing was used up; try later. |

### `POST /api/auth/verify`

Trades the code for a token. Not signed.

```json
{"email": "ana@example.com", "code": "481920", "device": "Ana's MacBook"}
```

`device` is a name the person will know this computer by, up to 100 characters. It may be empty.

Answers 200:

```json
{"token": "pc_...", "email": "ana@example.com", "new_account": false, "device_id": "0b1c...-uuid"}
```

- `token` is shown once and only here. The app keeps it in its encrypted store and sends it with
  every request. The server keeps only a hash of it.
- `email` is the address as the server spells it (trimmed, lower case).
- `new_account` is true when this sign-in made the account. A new account has a wallet and whatever
  free allowance the admin has set, given once to a mailbox however it is spelled.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `bad_email` | Not an email address. |
| 401 | `wrong_code` | The code is wrong, has been used, or has expired. A code works once, lasts ten minutes and is thrown away after five wrong guesses; the person then asks for a new one. |
| 429 | `too_many` | Too many attempts from this address in the hour. |
| 403 | `blocked` | The account has been blocked. |

Each computer that signs in has a token of its own. Signing in on a second computer does not end
the first.

### `GET /api/auth/me`

Who the token belongs to. A cheap way to learn whether a stored token still works.

```json
{"email": "ana@example.com", "device": {"id": "0b1c...-uuid", "name": "Ana's MacBook", "signed_in_at": "2026-12-31T10:15:02.120000+00:00"}}
```

### `POST /api/auth/signout`

Ends this computer's token. Answers 204 with no body. Other computers stay signed in. The app
forgets the token whatever the answer is.

## The account

### `GET /api/v1/account`

What the app shows about the account: who is signed in, what they can spend, and what things cost.

```json
{
  "email": "ana@example.com",
  "contact_email": "help@example.com",
  "currency": "INR",
  "balance_micros": 412500000,
  "free": {"notes_tokens": 180000, "stt_seconds": 3600},
  "prices": {
    "stt_second": 8000,
    "notes_read_1k": 30000,
    "notes_written_1k": 120000,
    "notes_cache_read_1k": 3000,
    "notes_cache_write_1k": 37500
  }
}
```

- `contact_email` is where the person can write about their account, in private. It is empty
  until one has been set, and the app then shows none.
- `balance_micros` is the wallet, less whatever requests in progress have set aside. It is never
  below zero.
- `free` is what is left of the free allowance, in its own units.
- `prices` are in micros: `stt_second` for one second of audio, the others for a thousand tokens.
  A price nobody has set yet is `null`, and that kind of request is refused with `not_priced`.
  Prices can change; the app reads them when it shows them and does not keep them.

The numbers above are examples, not the real prices.

### `POST /api/v1/account/delete`

Deletes the account for good. The app asks the person to type their email address again, and
sends it:

```json
{"email": "ana@example.com"}
```

Answers 204 with no body. From then on the token is refused with `signed_out`, on this computer
and on every other, and the app forgets it as it does after signing out.

- The email address, the sign-ins, the GSTIN and state, and the app's identifiers for recordings
  are removed.
- Whatever is in the wallet, and what is left of the free allowance, is given up and not
  refunded. The app says so, with the amount, before it asks.
- Payments, receipts and charges are kept, with nothing that names the person.
- Signing in again with the same address makes a new account with an empty wallet and no free
  allowance.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `wrong_email` | The address sent is not the account's. Nothing was deleted. |
| 409 | `busy` | A transcription or notes are still being made. Try again in a minute. |

## Transcription

### `POST /api/v1/audio/transcriptions`

Takes one piece of audio and gives back its text.

The body is `multipart/form-data`:

| Field | |
|---|---|
| `file` | The audio as a WAV file. Required. |
| `language` | A language code such as `en` or `hi`, up to 12 characters. Optional; without it the model works the language out. |

Other fields an OpenAI client sends, such as `model` and `response_format`, are accepted and
ignored: the admin chooses the model.

Answers 200:

```json
{
  "text": "Good morning. Shall we start with the budget?",
  "segments": [
    {"id": 0, "start": 0.0, "end": 2.4, "text": "Good morning."},
    {"id": 1, "start": 2.4, "end": 5.1, "text": " Shall we start with the budget?"}
  ],
  "duration": 5.1,
  "usage": {"seconds": 6, "free_seconds": 6, "charged_micros": 0}
}
```

- `segments` have times in seconds from the start of this file. A model that gives no timings
  answers with one segment covering the whole file. Silence answers with no segments and empty text.
- `duration` is the length of the audio in seconds, read from the file itself.
- `usage.seconds` is what was counted: the length rounded up to a whole second. `free_seconds` of
  it came from the free allowance and `charged_micros` was taken from the wallet for the rest.
- A file with no audio in it answers at once with empty text and is neither charged nor counted
  against any limit.

**Size.** One request may carry up to 25 MB. A longer recording is sent as several requests, one
piece after another, each with the same `X-Recording-Id` and an `Idempotency-Key` of its own; the
app joins the text and shifts each piece's segment times by where the piece starts. Each piece is
rounded up to a whole second by itself.

**Time.** The answer comes when the whole piece is transcribed. Allow five minutes before giving up.

| Status | `error` | Meaning | What the app does |
|---|---|---|---|
| 422 | `no_audio` | There is no `file` in the form. | A fault of the app. |
| 415 | `not_wav` | The file is not a readable WAV file. | A fault of the app. |
| 413 | `too_big` | The file is over the size limit. | Sends smaller pieces. |
| 402 | `no_funds` | The allowance is used up and the wallet does not cover this piece. | See [When the wallet is empty](#when-the-wallet-is-empty). |
| 429 | `busy` | Too many of this account's requests are running at once. | Waits `Retry-After` seconds and sends it again. |
| 429 | `too_many` | The account has made its transcription requests for the hour. | Waits `Retry-After` seconds, or tells the person when it can go on. |
| 409 | `in_progress` | A request with this `Idempotency-Key` is still running. | Waits and sends it again with the same key. |
| 409 | `id_reused` | This `Idempotency-Key` was used for a notes request. | A fault of the app. |
| 503 | `not_priced` | No price is set for transcription. | Shows the message; nothing to retry soon. |
| 503 | `not_set_up` | No model is chosen for transcription. | Shows the message; nothing to retry soon. |
| 502 | `failed` | The models could not transcribe it just now. Nothing was charged. | Sends it again later with the same key. |

## Notes

### `POST /api/v1/chat/completions`

Takes messages and gives back what the model writes. The app sends the transcript and its
instructions as it would to OpenAI.

```json
{
  "messages": [
    {"role": "system", "content": "You write meeting notes..."},
    {"role": "user", "content": "Transcript: ..."}
  ],
  "stream": true,
  "max_tokens": 4000
}
```

- `messages` is required. Each has a `role` of `system`, `user` or `assistant` and its `content`
  as text, or as OpenAI's list of parts where every part has `text`. At least one `user` message
  must have text in it. Images and tools are not taken.
- `stream`: `true` for the notes as they are written, otherwise one answer at the end.
- `max_tokens` (or `max_completion_tokens`) is the most that may be written. The server's own
  limit, 16,000 tokens, applies when this is absent or larger. Before the work starts the server
  sets aside the cost of everything sent plus everything that may be written.
- An account that cannot cover that much is not refused: the model is held to as much writing as
  the free allowance and the wallet pay for, and `finish_reason` is `length` if the notes reach
  that. The answer is 402 `no_funds` only when fewer than 1,000 written tokens are covered.
- `model` and everything else an OpenAI client sends (`temperature` and so on) are accepted and
  ignored. The answer's `model` is always `potluck-notes`.

The request body may be up to 2 MB.

**Without `stream`,** answers 200:

```json
{
  "id": "chatcmpl-7e0d...-uuid",
  "object": "chat.completion",
  "created": 1798712102,
  "model": "potluck-notes",
  "choices": [{"index": 0, "message": {"role": "assistant", "content": "## Summary\n..."}, "finish_reason": "stop"}],
  "usage": {
    "prompt_tokens": 5210,
    "completion_tokens": 640,
    "total_tokens": 5850,
    "prompt_tokens_details": {"cached_tokens": 0},
    "free_tokens": 5850,
    "charged_micros": 0
  }
}
```

`finish_reason` is `stop`, or `length` when the notes were cut off at the limit or at what the account covers. `usage` is OpenAI's
with two fields added: `free_tokens` came from the free allowance and `charged_micros` was taken
from the wallet for the rest.

**With `stream`,** answers 200 as `text/event-stream`, in OpenAI's form. Each event is a line
`data: {...}` followed by a blank line:

1. A first piece whose `delta` is `{"role": "assistant", "content": ""}`.
2. A piece for each run of text, with `delta` `{"content": "..."}`.
3. A piece with an empty `delta` and the `finish_reason`.
4. A piece with `"choices": []` and the `usage` shown above.
5. `data: [DONE]`.

Nothing is answered, not even the status, until a model has written its first words, so that a
failure before then is still an ordinary error with its status. That can take a while with a long
transcript. Allow five minutes before giving up.

If the model fails part of the way through, the stream ends with this in place of steps 3 to 5,
and no `[DONE]`:

```
data: {"error": {"error": "failed", "message": "The notes stopped part of the way through. You were not charged. Try again."}}
```

The app throws away what it had and may send the request again. A stream that simply ends without
`[DONE]` and without this line was cut off on the way: see the next paragraph.

**If the app goes away** before the end, the server still reads the notes to the end and charges
for them. Sending the request again with the same `Idempotency-Key` writes the notes again without
charging again.

| Status | `error` | Meaning | What the app does |
|---|---|---|---|
| 422 | `bad_messages` | The body is not JSON, or the messages are not as described. | A fault of the app. |
| 413 | `too_big` | The body is over the size limit. | Tells the person the transcript is too long for Potluck Cloud. |
| 402 | `no_funds` | The allowance and the wallet do not cover what this may come to. | See [When the wallet is empty](#when-the-wallet-is-empty). |
| 429 | `busy` | Too many of this account's requests are running at once. | Waits `Retry-After` seconds and sends it again. |
| 429 | `too_many` | The account has made its notes requests for the hour. | Waits `Retry-After` seconds, or tells the person when it can go on. |
| 409 | `in_progress` | A request with this `Idempotency-Key` is still running. | Waits and sends it again with the same key. |
| 409 | `id_reused` | This `Idempotency-Key` was used for a transcription request. | A fault of the app. |
| 503 | `not_priced` | A price for notes is not set. | Shows the message; nothing to retry soon. |
| 503 | `not_set_up` | No model is chosen for notes. | Shows the message; nothing to retry soon. |
| 502 | `failed` | The models could not write the notes just now. Nothing was charged. | Sends it again later with the same key. |

## How a request is charged

- The free allowance is used first and the wallet pays for the rest, in proportion: with a third
  of a request's tokens free, two thirds of its price is charged.
- Audio is charged by the second, a part of a second counting as a whole. Notes are charged by the
  model's own count of tokens, at the price for each kind, rounded up to a whole micro.
- The price is the one in force when the request started.
- A request that fails is charged nothing.
- A request that comes to more than was expected is charged at most what the wallet has. The
  wallet never goes below zero.

## Sending a request again

A transcription or notes request is named by its `Idempotency-Key`. The app makes a new key for
each piece of work, a UUID is enough, keeps it until the work has succeeded, and sends the same key
every time it tries that piece of work again.

| What happened to the first try | What sending the same key again does |
|---|---|
| It failed (`failed`, or the connection dropped before the server took it). | Runs as a new try. |
| It is still running. | Refused with 409 `in_progress`. Wait and try again. |
| It finished and was charged, but the answer never reached the app. | Does the work again and answers in full. **It is not charged again**; `usage` shows the first charge. |

- A key belongs to one account and one kind of work. Using a transcription's key for notes, or the
  other way round, is refused with 409 `id_reused`.
- Keys are remembered for good. A key is not used again for different work.
- A request sent without the header is given a key by the server, so each send is charged.
- Every try counts towards the account's requests for the hour, whether or not it is charged.
- A request that never finished, because the server stopped, goes on holding what it set aside.
  The balance shown is lower by that much. It is given back when the account's next transcription
  or notes request starts, once 30 minutes have passed.

## When the wallet is empty

402 `no_funds` means the request was not started and nothing was charged. The free allowance for
that kind of work is used up and the wallet does not cover what the request may come to.

The app:

1. Keeps the recording and whatever is already transcribed. Nothing is lost.
2. Tells the person, with the message, and offers to add money ([Top-ups](#top-ups)).
3. After money is added, sends the same request again with the same `Idempotency-Key`.

A recording sent in pieces can run out part of the way through. The pieces already transcribed
stay transcribed and charged; the app goes on from the piece that was refused.

To warn before a refusal, the app reads `balance_micros`, `free` and `prices` from
[`GET /api/v1/account`](#get-apiv1account) and works out what a recording will come to. This is a
guide only: the server decides.

## When a limit is hit

Each account may make so many transcription requests and so many notes requests an hour, and have
so many running at once. An admin sets the numbers, so the app does not assume them.

| Status | `error` | `Retry-After` | What the app does |
|---|---|---|---|
| 429 | `busy` | A few seconds. | Waits and sends the request again. The person need not be told. |
| 429 | `too_many` | The seconds until the hour's count starts again. | Waits if that is short. Otherwise keeps the work, tells the person when it can go on, and carries on then. |

A long recording sent in pieces is the usual way to reach `too_many`. The app sends pieces one or
two at a time, not all at once, which also keeps it clear of `busy`.

Sign-in has limits of its own, described under [Signing in](#signing-in), and so has starting
payments.

## Usage

### `GET /api/v1/usage/recording?id=<recording id>`

Everything charged for one recording, by the id the app sent as `X-Recording-Id`.

```json
{
  "recording_id": "rec_20261231_101500",
  "charged_micros": 2480000,
  "first_at": "2026-12-31T10:20:11Z",
  "last_at": "2026-12-31T10:24:40Z",
  "transcription": {"requests": 3, "seconds": 1710, "free_seconds": 1400, "charged_micros": 2480000},
  "notes": {"requests": 1, "tokens": 5850, "tokens_read": 5210, "tokens_written": 640, "free_tokens": 5850, "charged_micros": 0}
}
```

Only finished, charged requests are counted. A recording the server has never heard of answers the
same shape with zeros and `null` times, not an error.

### `GET /api/v1/activity?limit=50&before=<time>`

Recent usage and what was added to the wallet or the allowance, newest first.

```json
{
  "items": [
    {"type": "usage", "kind": "notes", "recording_id": "rec_20261231_101500", "at": "2026-12-31T10:24:40Z", "requests": 1, "charged_micros": 0, "tokens": 5850, "free_tokens": 5850},
    {"type": "usage", "kind": "transcription", "recording_id": "rec_20261231_101500", "at": "2026-12-31T10:23:02Z", "requests": 3, "charged_micros": 2480000, "seconds": 1710, "free_seconds": 1400},
    {"type": "topup", "at": "2026-12-30T16:02:10Z", "unit": "micros", "amount": 500000000, "topup_id": "5f0c...-uuid", "receipt_number": "PC/2026-27/000042"},
    {"type": "allowance", "at": "2026-12-29T09:00:00Z", "unit": "stt_seconds", "amount": 3600}
  ],
  "next_before": null
}
```

- A `usage` item is one recording's transcription, or its notes, as one line however many requests
  it took. `kind` is `transcription` (with `seconds` and `free_seconds`) or `notes` (with `tokens`
  and `free_tokens`). Requests that named no recording are a line each, with an empty
  `recording_id`.
- The other types are what was added: `topup` (paid in), `manual` (entered by an admin; can be
  negative), `refund` and `allowance` (free allowance given). `unit` is `micros`, `stt_seconds` or
  `notes_tokens`, and `amount` is in that unit.
- A `topup` item also has `topup_id` and `receipt_number`: the payment it came from, which is what
  its [receipt](#get-apiv1wallettopupsidreceiptformatjsonhtml) is asked for by. Both are `null`
  for money that was credited without a payment page behind it.
- `limit` is 1 to 100 and 50 when left out. A page can be a little longer than `limit`, so that
  lines written at the same instant are never split between two pages.
- For the next page, send `next_before` back as `before`, exactly as given and encoded for a URL.
  `null` means there is no more.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `bad_time` | `before` has no zone. Send it as an earlier answer gave it. |

## Top-ups

The person adds money on a payment page in their browser. The app starts the payment, opens the
page, and asks how it stands until it is paid or has closed. The app never sees card details.

### `GET /api/v1/wallet/topups/options`

Whether money can be added now, and the amounts to offer.

```json
{
  "enabled": true,
  "upi": true,
  "ask": true,
  "currency": "INR",
  "min_rupees": 100,
  "max_rupees": 10000,
  "suggested": [200, 500, 1000],
  "gst": null,
  "billing": {"gstin": "", "state": ""},
  "terms_url": "https://example.com/cloud/terms.html",
  "privacy_url": "https://example.com/cloud/privacy.html"
}
```

- `gst` is `null` while no tax is charged. Once the seller is registered it is
  `{"percent": "18", "kind": "cgst_sgst", "states": [{"code": "27", "name": "Maharashtra"}, ...]}`,
  and the tax is inside the amount paid: of every `100 + percent` paid, 100 reaches the wallet.
  The app says so before the person pays, and offers `states` for them to say where they are.
  `kind` is `igst` for one tax, rounded to the paisa, or `cgst_sgst` for two halves, each rounded
  to the paisa.
- `billing` is what the person has given for their invoices: their own GSTIN and their state's
  code. Either may be empty.

- With `enabled` false the app does not offer the payment page.
- With `upi` true the app offers to pay by [UPI](#paying-by-upi). It may be on while `enabled`
  is off, and the other way round.
- With `ask` true the app offers to [ask for another way to pay](#post-apiv1walletask).
- With all three false the app does not offer to add money.
- Amounts are whole rupees. `suggested` may be empty.
- `terms_url` and `privacy_url` are links the app shows beside the pay button. Either can be
  empty, and the app then shows no link for it.

### `POST /api/v1/wallet/topups`

Starts a payment.

```json
{"rupees": 500}
```

Answers 200 with the payment:

```json
{
  "id": "5f0c...-uuid",
  "rupees": 500,
  "status": "created",
  "url": "https://rzp.io/i/AbCdEf",
  "expires_at": "2026-12-31T11:00:00Z",
  "paid_micros": 0,
  "receipt_number": null
}
```

The app opens `url` in the person's browser and remembers `id`. `credited_micros` and
`gst_percent` are described below.

| Status | `error` | Meaning |
|---|---|---|
| 503 | `not_set_up` | Payments are not being taken. |
| 422 | `bad_amount` | Outside the least and most allowed. The message says the range. |
| 429 | `too_many` | Too many payments started in the hour. |
| 502 | `failed` | The payment page could not be made. Nothing was charged; try again. |

### `GET /api/v1/wallet/topups/{id}`

How a payment stands. The answer is the payment as above, with the wallet added:

```json
{
  "id": "5f0c...-uuid",
  "rupees": 500,
  "status": "paid",
  "url": "",
  "expires_at": "2026-12-31T11:00:00Z",
  "paid_micros": 500000000,
  "credited_micros": 500000000,
  "gst_percent": null,
  "receipt_number": "PC/2026-27/000042",
  "balance_micros": 912500000
}
```

| `status` | Meaning |
|---|---|
| `created` | The page is open and unpaid. `url` is the page. |
| `paid` | The money is in the wallet. `paid_micros` is what was paid, `credited_micros` is what reached the wallet, and `receipt_number` is set. |
| `expired` | The page closed unpaid. |
| `cancelled` | The page was cancelled. |
| `failed` | The page could never be made. |

`url` is empty in every status but `created`.

`gst_percent` is `null` for a payment that carries no tax. For one that does, it is the rate, set
when the payment was started, and `credited_micros` is `paid_micros` less the tax.

While the payment is `created` the app asks every few seconds, and stops when the status changes
or `expires_at` has passed. Asking is what brings a payment in promptly, so the app also asks once
when its window comes back to the front. After paying, the browser lands on a page of ours,
`GET /api/payments/done`, which only says to go back to the app; the wallet is never credited by
that visit.

A payment that is not the account's own answers 404 `not_found`, as one that does not exist does.

### `PUT /api/v1/wallet/billing`

The person's own GSTIN and state, for their tax invoices. Both are optional, and sending neither
clears them.

```json
{"gstin": "29AAGCB7383J1Z4", "state": "29"}
```

Answers 200 with what was kept. A GSTIN is written in capitals, and its first two digits replace
whatever `state` was sent. `state` is a code from `gst.states` in the options.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `bad_gstin` | Not a GSTIN. |
| 422 | `bad_state` | Not a state's code. |

It applies to payments started afterwards.

### Paying by UPI

A payment by UPI is confirmed by a person, not by a payment service. The app shows a QR code, the
person pays it from their UPI app and types the transaction number (UTR) that app shows, and an
admin then finds the payment and approves it. The wallet is credited on approval, which may take
hours.

#### `POST /api/v1/wallet/upi`

Starts a UPI payment.

```json
{"rupees": 500}
```

Answers 200 with the payment, as `POST /api/v1/wallet/topups` does, and what to pay it by:

```json
{
  "id": "5f0c...-uuid",
  "rupees": 500,
  "status": "created",
  "method": "upi",
  "url": "",
  "reference": "PC5F0C12AB",
  "utr": "",
  "note": "",
  "upi": {
    "vpa": "potluck@okbank",
    "payee": "Potluck Labs",
    "link": "upi://pay?pa=potluck@okbank&pn=Potluck%20Labs&am=500.00&cu=INR&tn=...&tr=PC5F0C12AB",
    "qr_svg": "<svg ...>"
  }
}
```

The app shows `qr_svg` as a picture, with `vpa`, `payee` and the amount beside it for someone who
types them in. `qr_svg` is shown as an image, never put into the page as markup. `upi` is given
only here, so the app keeps it while the person pays.

| Status | `error` | Meaning |
|---|---|---|
| 503 | `not_set_up` | UPI payments are not being taken. |
| 422 | `bad_amount` | Outside the least and most allowed. The message says the range. |
| 429 | `too_many` | Three payments are already waiting to be checked, or too many were started in the hour. |

#### `POST /api/v1/wallet/upi/{id}/utr`

The person has paid. Spaces in the number are ignored.

```json
{"utr": "412345678901"}
```

Answers 200 with the payment, now `pending`. The admins are emailed.

| Status | `error` | Meaning |
|---|---|---|
| 422 | `bad_utr` | Not a 12-digit number. |
| 409 | `utr_used` | That number was already given for a payment, by this account or another. |
| 409 | `already_sent` | This payment already has its number. |
| 404 | `not_found` | Not a UPI payment of this account. |

From here the app asks `GET /api/v1/wallet/topups/{id}` now and then, and when its window comes
back to the front. There is no need to ask every few seconds: a person decides it.

| `status` | Meaning |
|---|---|
| `created` | The QR code was given and no number has been sent. Such a payment can be left; starting another is fine. |
| `pending` | Waiting for an admin. Nothing is in the wallet yet. |
| `paid` | Approved. The money is in the wallet and `receipt_number` is set. |
| `rejected` | Turned down. Nothing was credited. `note` says why, in the admin's words, and the person is emailed the same. |

#### `GET /api/v1/wallet/upi`

The account's five latest UPI payments that were sent to be checked, newest first, each as
above without `upi`: `{"requests": [...]}`. The app uses it to show what is still waiting after it
was closed and opened again.

### `POST /api/v1/wallet/ask`

Asks for another way to pay, for someone who cannot pay by UPI. It only emails the admins, who
write back to the account's address; nothing else happens on the server.

```json
{"message": "I am in Berlin and have no UPI."}
```

`message` is optional, up to 1000 characters. Answers 204.

| Status | `error` | Meaning |
|---|---|---|
| 503 | `not_set_up` | There is nobody to send it to. |
| 429 | `too_many` | Three were sent in a day. |
| 502 | `failed` | It could not be sent. Try again later. |

### `GET /api/v1/wallet/topups/{id}/receipt?format=json|html`

The receipt for a paid top-up, or its tax invoice if it carried GST. The same document is emailed
when the payment is credited.

With `format=json`, or without `format`:

```json
{
  "kind": "receipt",
  "number": "PC/2026-27/000042",
  "paid_at": "2026-12-31T10:41:07Z",
  "seller": {"name": "Example Seller", "address": "Hyderabad, India"},
  "customer": "ana@example.com",
  "for": "Potluck Cloud wallet top-up",
  "amount_micros": 500000000,
  "amount": "₹500.00",
  "currency": "INR",
  "paid_through": "Razorpay",
  "payment_id": "pay_AbCdEf123",
  "credited_micros": 500000000,
  "tax": null,
  "note": "...",
  "terms_url": "https://example.com/cloud/terms.html"
}
```

For a payment with no tax, `tax` is `null` and `note` says why. `seller` fields and `terms_url`
can be empty.

For a payment that carried GST, `kind` is `tax_invoice`, `number` is from the invoices' own series
(`INV/2027-28/000001`), `note` is empty, `credited_micros` is less than `amount_micros`, and `tax`
is:

```json
{
  "seller_gstin": "27AAPFU0939F1ZV",
  "customer_gstin": "",
  "sac": "998431",
  "place_of_supply": "Maharashtra (27)",
  "percent": "18",
  "taxable_micros": 423720000,
  "tax_micros": 76280000,
  "lines": [
    {"name": "CGST 9%", "micros": 38140000},
    {"name": "SGST 9%", "micros": 38140000}
  ]
}
```

`lines` is one line of IGST when the customer is in another state than the seller.

With `format=html` the answer is a complete page that can be printed. It needs the token like any
other route, so the app fetches it and shows or saves it; the address cannot simply be opened in a
browser.

| Status | `error` | Meaning |
|---|---|---|
| 404 | `not_found` | There is no such payment for this account, or it has not been paid. |

## Every error

| `error` | Status | Where |
|---|---|---|
| `signed_out` | 401 | Any signed route |
| `blocked` | 403 | Any signed route, and checking a code |
| `wrong_email` | 422 | Deleting the account |
| `busy` | 409 | Deleting the account |
| `bad_email` | 422 | Signing in |
| `domain_blocked` | 403 | Asking for a code |
| `too_soon` | 429 | Asking for a code |
| `email_failed` | 503 | Asking for a code |
| `wrong_code` | 401 | Checking a code |
| `too_many` | 429 | Signing in, transcription, notes, starting a payment, asking for another way to pay |
| `busy` | 429 | Transcription, notes |
| `no_funds` | 402 | Transcription, notes |
| `in_progress` | 409 | Transcription, notes |
| `id_reused` | 409 | Transcription, notes |
| `not_priced` | 503 | Transcription, notes |
| `not_set_up` | 503 | Transcription, notes, starting a payment |
| `failed` | 502 | Transcription, notes, starting a payment; also inside a notes stream |
| `no_audio` | 422 | Transcription |
| `not_wav` | 415 | Transcription |
| `too_big` | 413 | Transcription, notes |
| `bad_messages` | 422 | Notes |
| `bad_time` | 422 | Activity |
| `bad_amount` | 422 | Starting a payment |
| `bad_utr` | 422 | Sending a UPI payment's number |
| `utr_used` | 409 | Sending a UPI payment's number |
| `already_sent` | 409 | Sending a UPI payment's number |
| `bad_gstin` | 422 | Billing details |
| `bad_state` | 422 | Billing details |
| `not_found` | 404 | A payment, a receipt |

An `error` the app does not know is shown by its `message`. New ones may be added.

## Not for the app

These exist on the server and are not the app's to call:

| Route | Who calls it |
|---|---|
| `GET /api/health` | An uptime checker. Not signed; says whether the server, its database and Redis are up. |
| `POST /api/payments/razorpay/webhook` | Razorpay, with its own signature (an unsigned call answers 401 `bad_signature`). |
| `GET /api/payments/done` | The person's browser, after paying. |
| `GET /api/metrics` | The operator's monitoring, with its own token. |
| `/api/admin/...` | The admin site. |

## What the server does not do yet

Things the app might expect and will not find. Each needs a ticket before the app can rely on it.

- **A copy of the account's data.** The person asks at `contact_email`.
- **Listing the computers signed in**, or signing another one out. A token ends only when its own
  computer signs out.
- **A version of this contract** the app can ask for. Until there is one, changes that would break
  an app already released are not made.
- **Audio other than WAV**, and uploads over the size limit in one request.

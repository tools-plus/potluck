# Potluck Cloud in the app

Potluck Cloud transcribes recordings and writes notes for you, paid as you go. This page covers choosing it in the app, signing in, what is sent and how it is charged.

> **Potluck Cloud is not available yet.** Nothing about it appears in the app until the service starts. This page is published so that it can be read in advance.

## What it is

Potluck needs two things done for a recording: the speech turned into text, and the text turned into notes. Each can be done by a model on your computer, by a service you have your own API key for, or by Potluck Cloud.

Potluck Cloud is the choice with nothing to set up. There is no API key to get and no model to pick: you sign in with your email, and pay for what you use from a wallet.

It is optional. Models on your computer and your own API keys work as before, with no account.

## Choosing it

Potluck Cloud is one of the services in two places:

- **Settings, Transcript tab, Service.** Potluck Cloud turns the speech into text.
- **Settings, Notes tab, Service.** Potluck Cloud writes the notes.

The two are separate. You can choose Potluck Cloud for one and something else for the other: for example Potluck Cloud for transcription and your own Claude Code subscription for the notes, or a model on your computer for transcription and Potluck Cloud for the notes.

The first-run setup offers the same two choices, and lets you sign in there.

With Potluck Cloud chosen there is no model to set. Potluck Cloud uses the model it has chosen for each job.

## Signing in

Open **Settings**, then the **Potluck Cloud** tab. Enter your email and press **Send code**. A six-digit code is emailed to you; enter it and press **Sign in**.

- There is no password. You get a new code each time you sign in on a computer.
- An email that has not been used before becomes a new account.
- Each computer is signed in by itself. Signing out on one leaves the others signed in.
- The name of your computer is sent when you sign in, so that you can tell your computers apart.
- The sign-in is kept in the system keychain on macOS and in Credential Manager on Windows, with your API keys, and never in the settings file.

If Potluck Cloud is chosen and the computer is not signed in, nothing is sent. The recording is kept, and the app says that you need to sign in.

## What is sent

| You chose Potluck Cloud for | What is sent |
| --- | --- |
| Transcription | The audio of the recording, in pieces. |
| Notes | The transcript and your instructions for the notes. |

Potluck Cloud passes these to the AI model it uses and passes the answer back. It keeps no copy of the audio, the transcript or the notes. What it does keep is a record of each request: when it was made, how much audio or text it was, what it cost, and the app's own name for the recording, so that your usage can be shown to you recording by recording. The [privacy policy](https://potluck.mguptahub.com/cloud/privacy.md) has the whole of it.

Recordings, transcripts and notes stay in the folder on your computer, as always.

## While a call is being recorded

With **Transcribe** set to **While recording, after each pause**, each sentence is sent as the speaker finishes it, and its text appears within a few seconds. With **about every 30 seconds**, a piece is sent every half minute. With **When I stop**, nothing is sent until you stop.

The words that appear while someone is still speaking, which a model on your computer can show, are not shown with Potluck Cloud.

If the live transcript stops part of the way through a call, for example because the connection drops for a while, the recording carries on. When you stop, the whole recording is sent to be transcribed, and the part that was already transcribed live is charged again.

## How it is charged

- **Free allowance first.** If your account has a free allowance, it is used before your wallet.
- **Transcription is charged by the second of audio.** Each piece sent is counted up to the next whole second. Sending a call sentence by sentence therefore comes to a little more than sending it in long pieces.
- **Notes are charged by the amount of text** sent and written, as the model counts it.
- **A request that fails is not charged.**
- **Trying again is not charged twice.** If a recording stops part of the way through, for example because the connection drops, pressing **Transcribe again** sends it again without charging for the pieces that were already done. Transcribing a finished recording again, or writing its notes again, is new work and is charged.

Prices are set by Potluck Cloud and can change. The [terms of use](https://potluck.mguptahub.com/cloud/terms.md) cover payments and refunds.

## The wallet

**Settings, then Potluck Cloud** shows your wallet in rupees, any free allowance you have left, and the prices as they are now. **Refresh** reads them again.

### Adding money

1. Pick one of the amounts offered, or type a whole number of rupees within the range shown.
2. If Potluck Cloud charges GST, a line under the amount says how much of it is tax and how much is added to your wallet. The tax is inside the amount: paying ₹500 costs ₹500. Paying for a business? Open **Add your GSTIN**, enter it and save, and it is printed on your tax invoices.
3. Press **Pay in browser**. The payment page opens in your web browser. Card and bank details are entered there; they never pass through Potluck.
4. Come back to Potluck. It asks Potluck Cloud every few seconds how the payment stands, and the wallet shows the new amount as soon as the payment is in. There is nothing to restart.

If you closed the payment page by mistake, **Open the payment page again** brings it back. **Stop waiting** only stops the app from asking: a payment you do make on that page is still added, and **Refresh** shows it. A page that is cancelled or runs out of time charges nothing.

### Paying by UPI

Where **Pay by UPI** is offered, you pay from your own UPI app and a person at Potluck Cloud confirms the payment. It is not instant.

1. Pick or type the amount and press **Pay by UPI**. Potluck shows a QR code, with who is paid, the amount and a reference.
2. Scan the code with any UPI app and pay. If your app does not fill in the amount, type the amount shown.
3. Type the **UTR** into Potluck and press **I have paid**. The UTR is 12 digits with no letters. Your UPI app shows it in the payment's details, as UTR, UPI transaction ID or UPI Ref No. It is not the app's own transaction ID, which is longer and may start with a letter: in PhonePe, for example, the UTR is the number under **Debited from**.
4. The payment is listed as waiting. Once it is found in our bank account the money is added, usually within a day, and the receipt is emailed to you. If it cannot be found, nothing is added and an email says why.

A UTR can be used for one payment only. If you pressed **Cancel** after paying, start again with the same amount and type your UTR.

### Another way to pay

If you cannot pay in the ways offered, for example from outside India, open **Cannot pay this way? Ask for another**, say what would work for you and press **Send request**. That emails the people who run Potluck Cloud, with your account's email address, and they write back to you.

### Recent activity

Below the wallet is a list of what was used and what was added, newest first. A recording's transcription is one line however many pieces it was sent in, and its notes are another. Each line says what was charged, or **Free** when the allowance covered it. Money you added has a **Receipt** link, which opens a printable receipt in your browser; the same receipt is emailed to you when the payment arrives. A payment that included GST has a **Tax invoice** link instead, and the line shows what was added to the wallet after the tax.

## What a recording used

A recording that used Potluck Cloud shows a short line beside its date and length: **Potluck Cloud: ₹2.60**, or **Potluck Cloud: free** when your allowance paid for all of it. Click the line for the breakdown:

- **Transcription:** how much audio was sent, how much of it was free, and what was charged.
- **Notes:** how many tokens were read and written, how many were free, and what was charged.
- **Total,** with the dates of the first and the last request.

Each line adds up everything done for that recording, so transcribing it again or rewriting its notes makes the line larger; the number of requests is shown under it. Work that failed is not counted. The figures are those of the account signed in on this computer. A recording that never used Potluck Cloud shows nothing extra.

## When the allowance and the wallet run out

Recording never depends on the wallet: sound is recorded on your computer whatever your balance is. Only transcription and notes can be refused.

**Before a call.** When Potluck Cloud is your chosen service and your allowance and wallet together cover less than 30 minutes of transcription, a line under **Start recording** says how much is left, with an **Add money** link. You can still record.

**When work is refused.** The request is not started and nothing is charged. The recording and whatever is already transcribed are kept. The recording is marked **Waiting for money** and says why, with two buttons:

- **Add money.** Once a payment arrives, Potluck carries on with every recording that was waiting for one, from the step that was refused.
- **Use another service.** Opens Settings so you can choose a model on this computer or your own API key. Then press the third button on the notice, **Transcribe now** or **Write the notes**. It does only the step that is waiting, so a transcript you already have is not transcribed and charged again.

If you added money some other way, for example on another computer, press the same button.

When little is left, notes are still written, as long as the account covers the transcript and about 1,000 tokens of writing. They are held to what the account covers. If they reach that and stop early, the recording says **The notes were cut short**: add money and press **Rewrite notes**.

**During a call.** The live transcript stops and the recording carries on. Nothing of the call is lost.

## Limits

An account may make a set number of requests an hour and have a few running at once. The app waits by itself when the wait is short. When it is long, the app keeps the recording and says when it can go on.

## Deleting your account

In **Settings → Potluck Cloud**, below **Sign out**, open **Delete my Potluck Cloud account**, type your email address and press **Delete account**.

- Your email address is removed from Potluck Cloud, and every computer is signed out.
- Whatever is in the wallet, and what is left of the free allowance, is given up and not refunded. The amount is shown before you confirm.
- Records of payments are kept, without your name, because the law requires them.
- Nothing on your computer is removed: recordings, transcripts and notes stay where they are.
- It cannot be undone. Signing in again with the same address makes a new account with an empty wallet and no free allowance.

An account cannot be deleted while a transcription or notes are being made for it; try again a minute later. To write to us about your account in private, use the address shown on the same tab.

## If your sign-in ends

If Potluck Cloud answers that this computer is no longer signed in, the app forgets the sign-in and asks for a new code on the Potluck Cloud tab. Recordings, including one in progress, are not affected.

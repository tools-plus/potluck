# Potluck Cloud privacy policy

What Potluck Cloud receives, what it keeps, and who else sees it.

Last updated: 2 January 2027

> **Potluck Cloud is not available yet.** This page takes effect on the day the service starts. Until then it is published so that it can be read in advance.

## What this covers

Potluck is an app that records calls on your own computer. Used by itself it has no account and sends nothing to us; the [app's privacy page](https://potluck.mguptahub.com/docs/privacy.md) describes that.

Potluck Cloud is an optional paid service inside the app. If you sign in to it, the app sends audio to be transcribed, and transcripts to be turned into notes, through our server to an AI provider, and you pay for that from a wallet. This policy covers Potluck Cloud only.

Potluck Cloud is provided by Manish Gupta, carrying on business as MGuptaHub Tech Labs, a sole proprietorship registered under the Udyam Registration framework in India ("we", "us").

## What passes through and is not kept

When you transcribe or write notes with Potluck Cloud, the app sends us:

- the audio to transcribe;
- for notes, the transcript, your instructions, and anything else the app includes in the request, such as speaker names.

Our server passes these to the AI provider and passes the answer back to the app. **We do not store the audio, the transcript, your instructions or the notes, and we do not write them to our logs.** They exist on our server only while the request is being handled. Your recordings, transcripts and notes stay as files on your own computer.

## What we keep

| What | Why |
| --- | --- |
| Your email address | It is your account. Sign-in codes and receipts are sent to it. |
| The devices signed in to your account: a name for each, and when it signed in and was last used | To keep you signed in, and to let a device be signed out. |
| A record of each transcription and each set of notes: when, how long the audio was or how many tokens were used, which model did it, what it cost, and the app's own identifier for the recording | To charge the right amount and to show you what you were charged for. The record holds no words from the recording. |
| Your wallet: every amount added and every charge | To know your balance, and as our accounts. |
| Each top-up: the amount, when it was paid, the payment processor's reference or the UPI transaction number (UTR) you typed, and the receipt number | To credit your wallet and to give you a receipt. |
| If you ask for another way to pay: what you wrote, sent to us as an email with your email address | To answer you. |
| If your account is blocked or credited by hand, a note of who did it and why | To be able to account for it. |

For a short time we also hold your network address (IP address), to limit how often sign-in codes can be asked for and to keep the service from being abused. The server in front of the service may keep ordinary access logs: the address, the time and which part of the service was called, never what was sent.

We do not use analytics or advertising trackers, we do not build a profile of you, and we do not sell or rent personal data.

## Who else receives data

| Who | What they receive | Why |
| --- | --- | --- |
| The AI providers that do the transcription and write the notes | The audio, or the transcript and instructions. They are not told who you are: your email address and account are not sent with a request. | To do the work you asked for. |
| Razorpay, the payment processor, when you pay on its page | Your email address and the amount, and whatever you enter on its payment page. We never see or hold your card, UPI or bank details. A payment by UPI from your own app does not go through Razorpay: we see what our bank shows for it, which is the amount, the UTR and the name on your UPI account. | To take payment. |
| Our email service | Your email address and the message: a sign-in code or a receipt. | To deliver it. |
| Our hosting provider | It runs the server and stores the database and its backups. | To run the service. |

**The AI providers in use today:** [to be listed before Potluck Cloud starts: each provider's name, what it is used for, and a link to its own data terms]. Each handles what it receives under its own terms. This list is updated when a provider changes.

Some of these companies are outside India, so what you send may be processed outside India.

We give out personal data otherwise only when the law requires it.

## How long it is kept

- Audio, transcripts, instructions and notes: not kept.
- Network addresses used for limits: minutes to hours.
- Sign-in codes: ten minutes.
- Your email address, devices and the app's identifiers for your recordings: until the account is deleted.
- After an account is deleted: a one-way fingerprint of its mailbox, which cannot be turned back into the address. It is kept only so that a deleted account cannot return for a second free allowance or to escape a block.
- Records of payments, receipts and wallet charges: for as long as tax and accounting law requires, even after an account is deleted.
- Backups of the database: a limited time, after which they are deleted in turn.

## How it is protected

The connection between the app and the service is encrypted. Sign-in is by a one-time code sent to your email address; there is no password to leak. The keys we hold for the AI providers and for the payment processor are stored encrypted. No system is perfectly secure; if a breach affects your data we will tell you and the authorities as the law requires.

## Your choices and rights

- You can stop using Potluck Cloud at any time by signing out. The app keeps working with your own models or services.
- You can see your balance, what you were charged for, and your receipts in the app.
- You can delete your account yourself in the app, in Settings on the Potluck Cloud tab, or ask us to. Deleting an account removes the email address, the devices, any GSTIN you gave and the app's identifiers for your recordings. Records of payments, receipts and charges are kept as described above, attached to an account that no longer names you. Money left in the wallet is given up, as the [terms](https://potluck.mguptahub.com/cloud/terms.md#refunds) say.
- You can ask for a copy of the personal data we hold about you, or for it to be corrected.
- You can withdraw your consent to this processing by having your account deleted.
- If you are unhappy with how a request was handled, you can raise a grievance with us, and you may also have the right to complain to the data protection authority in India.

## People you record

A recording usually contains other people's voices and words. You decide what to record and what to send to Potluck Cloud, and you are responsible for telling those people and getting any agreement the law where you are requires.

## Children

Potluck Cloud is for adults. It is not meant for anyone under 18.

## Changes

When this policy changes, the date at the top changes, and the page's [history](https://github.com/tools-plus/potluck/commits/main/docs/cloud/privacy.html) shows what changed. If a change means more data is kept or shared, we will tell you by email or in the app before it takes effect.

## Contact

Questions, requests and grievances about your account or this policy can be sent, in private, to the email address shown in the app, in Settings on the Potluck Cloud tab, once you are signed in. If you cannot sign in, use [the project on GitHub](https://github.com/tools-plus/potluck/issues/new/choose): an issue there is public, so do not put your email address or other personal details in it; say that the matter is private and we will arrange a private way to continue.

---
id: help-licence
slug: help/licence-and-buying
title: Licence and buying
description: Private or Business, the 30-day trial and what follows, buying for €39 per person and year, the licence file, renewal and licences from IT.
kind: help
order: 5
updated: 2026-12-18
---

Noforgetti is free for you, privately and at work in organisations with fewer than 250 people. Organisations with 250 or more people, organisations that hand it out to their people, and the self-employed need Business. The app is the same for everyone, and nothing is ever locked.

## Private or Business

Private is free. It is for yourself, and at work in organisations with fewer than 250 people.

Business is for organisations with 250 or more people (no matter who installed Noforgetti), for organisations that hand it out to their people, and for the self-employed. It costs €39 per person and year, plus VAT where it applies. The page [Noforgetti for companies](/business/) shows who pays and who does not.

On the first start you accept the [licence terms](https://github.com/noforgetti/noforgetti/blob/main/LICENSE) and answer whether you use it privately or for business. You can change the answer any time under Settings → Licence. Noforgetti does not check the answer and does not count people.

![The Licence page in the settings](/images/app/settings-licence-en.png)

*The Licence page during the trial, with the buttons "Buy a licence" and "Load licence file…".*

## The 30-day trial and what follows

Choosing Business starts a trial of 30 days. Everything works as always. The sidebar shows "Business trial · 23 days left". The trial starts once. Switching between Private and Business does not restart it.

After the trial the sidebar says "Business without a licence". When you open the window, a dialog "Your Business trial is over" appears, at most once a week and never during a recording. It shows how many calls and hours Noforgetti has recorded since you chose Business, counted on your computer only. It offers **Buy a licence**, **Load licence file…**, **Later** and the link "I only use Noforgetti privately after all". There is no notification, nothing appears in your notes, and nothing is locked.

## Buying

**Buy a licence** opens `license.noforgetti.com/buy` in the browser. There you confirm that you buy as a business or self-employed, enter the number of people, the name for the licence, the billing address and a VAT ID if you have one, and pay. Each person is one seat. Link is Stripe's checkout: it takes the payment, calculates the VAT and issues the invoice, so receipts show Link. We grant the licence.

## The licence file

After the purchase you get a licence file with the ending `.nflicense`. A double click opens Noforgetti on the Licence page and confirms that the licence is loaded. If that does not work, load it under Settings → Licence → **Load licence file…**. One file covers your whole team, and each person loads it.

Noforgetti checks the signature on your computer. A changed file, or one that is not from Noforgetti, is refused with a message. The card then shows the name on the licence, the seats and the end date.

## Renewal and the customer portal

Renewals reach the app by themselves. Between 45 days before the end date and 60 days after it, a few minutes after the start and then daily, Noforgetti asks the licence server for the newest file for your licence number. It sends nothing but the number. With Offline mode on, it asks nothing.

**Manage** opens the customer portal at `license.noforgetti.com/portal`. You sign in with the email address from the purchase. If a licence has run out, the card says so, everything keeps working, and **Renew** opens the portal.

## Switching back to Private

Click "I only use Noforgetti privately after all". A dialog asks you to tick "I am not self-employed, my organisation has fewer than 250 people, and it does not hand Noforgetti out to me". Only then **Switch to Private** works. With a valid licence there is no switch.

## A licence from your IT

IT can place one licence file for every user of a computer, in `C:\ProgramData\Noforgetti\license.json`. The card then says "Provided by your IT" and has no buy buttons. If it has expired, **Copy a note for IT** puts a message on the clipboard. If IT set up Noforgetti without a licence, the card says "Managed by your organisation · Licence missing", and the same button helps. [Deploying Noforgetti](/deploy/) has the steps for IT.

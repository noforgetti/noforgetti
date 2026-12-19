---
id: help-licence
slug: help/licence-and-buying
title: Licence, support and organisation package
description: Open source (GPL 3.0) and free for everyone. Chip in from €3, monthly or once, the organisation package for €39, licence file and renewal.
kind: help
order: 5
updated: 2026-12-19
---

Noforgetti is open source under the [GNU GPL 3.0](https://github.com/noforgetti/noforgetti/blob/main/LICENSE) and free for everyone: privately, at work and in organisations of any size. The app is the same for everyone, and nothing is ever locked. You may use, study, change and share Noforgetti. The name and logo stay protected ([notices](https://github.com/noforgetti/noforgetti/blob/main/NOTICE.md)).

## Support Noforgetti

Noforgetti is a private side project, with no company and no investors. If it helps you, chip in: €3, €10 or €15 a month (cancel any time) or €10, €20 or €30 once, or an amount of your own either way, invoice included. It pays for the server, the Windows certificate, the Apple developer account for the Mac and the tools I build with. Under Settings → Licence, "Support Noforgetti…" opens a small window with every amount, and each opens the checkout in your browser; more at [license.noforgetti.com/support](https://license.noforgetti.com/support).

You get a supporter licence file. Loaded in the app, it says thank you, and Noforgetti stops asking. The monthly one renews by itself like an organisation package; if you cancel, Noforgetti is simply free again, without any notice. It unlocks nothing, because nothing is locked.

30 days after the first start, Noforgetti asks "Enjoying Noforgetti?" once, never during a recording and never when your organisation manages Noforgetti. The dialog says how many meetings and hours Noforgetti has recorded since then, counted only on your computer. "No thanks" closes it, and it never comes back.

![The Licence page in Settings](/images/app/settings-licence.png)

*The Licence page with "Support Noforgetti…", "For organisations" and "Load licence file…".*

## The organisation package

Organisations that use Noforgetti officially get an invoice, support by email and a licence file as proof with the organisation package. It costs €39 per person and year, plus VAT where it applies. We ask organisations with 250 or more people to buy it; it is not an obligation. More on [Noforgetti for companies](/business/); the terms are in the [organisation package](https://github.com/noforgetti/noforgetti/blob/main/ORGANISATION-PACKAGE.md).

You buy it at `license.noforgetti.com/buy`. There you confirm that you buy as a business or self-employed, enter the number of people, the name for the licence file, the billing address and a VAT ID if you have one, and pay. Each person is a seat. Link is Stripe's checkout: Link takes the payment, calculates VAT and issues the invoice, which is why receipts say "Link".

## The licence file

After buying you get a licence file ending in `.nflicense`. A double-click opens Noforgetti on the Licence page and reports that it is loaded. If that does not work, load it under Settings → Licence → "Load licence file…". One file covers your whole team.

Noforgetti checks the signature on your computer. A changed file, or one that does not come from Noforgetti, is refused with a message. The card then shows the name, the seats and the end date.

## Renewal and customer portal

Renewals arrive by themselves. From 45 days before the end date until 60 days after it, Noforgetti asks the licence server a few minutes after start and then daily for the newest file for your licence number. It sends only that number. With offline mode on, it does not ask at all.

"Manage" opens the customer portal at `license.noforgetti.com/portal`. You sign in with the email address you bought with. If the package has run out, the card says so, everything keeps working, and "Renew" opens the portal.

## A licence file from IT

IT can place the licence file for all users of a computer at `C:\ProgramData\Noforgetti\license.json`. The card then says "Provided by your IT" and has no buttons. If it has run out, "Copy a note for IT" puts a message on the clipboard. The steps for IT are in [Deploy Noforgetti in your organisation](/deploy/).

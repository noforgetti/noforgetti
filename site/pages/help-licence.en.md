---
id: help-licence
slug: help/licence-and-buying
title: Licence, chipping in and support package
description: Free and open source (GPL 3.0). Chip in from €3, support packages for companies from €490 a year, licence file and renewal.
kind: help
order: 5
updated: 2026-12-31
---

Noforgetti is open source under the [GNU GPL 3.0](https://github.com/noforgetti/noforgetti/blob/main/LICENSE) and free for everyone: privately, at work and in organisations of any size. The app is the same for everyone, and nothing is ever locked. You may use, study, change and share Noforgetti. The name and logo stay protected ([notices](https://github.com/noforgetti/noforgetti/blob/main/NOTICE.md)).

## Support Noforgetti

I build Noforgetti on my own, without investors. If it helps you, chip in: €3, €10 or €15 a month (cancel any time) or €10, €20 or €30 once, or an amount of your own either way, invoice included. It pays for the server, the Windows certificate, the Apple developer account for the Mac and the tools I build with. Under Settings → Licence, "Support Noforgetti…" opens a small window with every amount, and each opens the checkout in your browser; more at [license.noforgetti.com/support](https://license.noforgetti.com/support).

You get a supporter licence file. Loaded in the app, it says thank you, and Noforgetti stops asking. The monthly one renews by itself; if you cancel, Noforgetti is simply free again, without any notice. It unlocks nothing, because nothing is locked.

30 days after the first start, Noforgetti asks "Enjoying Noforgetti?" once, never during a recording and never when your organisation manages Noforgetti. The dialog says how many meetings and hours Noforgetti has recorded since then, counted only on your computer. "No thanks" closes it, and it never comes back.

![The Licence page in Settings](/images/app/settings-licence-en.png)

*The Licence page: support Noforgetti or load a licence file at the top, the support packages for companies below.*

## Support packages for companies

Noforgetti is free for companies too. With a support package you get help by email straight from the developer and pay for further development, at a fixed price a year for the whole company. Small costs €490 (up to 50 people), Medium €990 (up to 250), Large €2,900 (more than 250), plus VAT where it applies. What is included is on [Noforgetti for companies](/business/#packages); the details are in the [terms](https://github.com/noforgetti/noforgetti/blob/main/SUPPORT-PACKAGE.md).

In the app, Settings → Licence → "See the support packages" leads there. You order with a short form. You confirm the order with a link we email you, then pay online by card or by bank transfer within 14 days. You get an invoice either way.

## The licence file

Supporters get a licence file ending in `.nflicense` after paying, companies with a support package get one by email once they have paid. A double-click opens Noforgetti on the Licence page and reports that it is loaded. If that does not work, load it under Settings → Licence → "Load licence file…". One file covers your whole team.

Noforgetti checks the signature on your computer. A changed file, or one that does not come from Noforgetti, is refused with a message. The card then shows the name, the number of people and the end date.

## Renewal and customer portal

Renewals arrive by themselves. From 45 days before the end date until 60 days after it, Noforgetti asks the licence server a few minutes after start and then daily for the newest file for your licence number. It sends only that number. With offline mode on, it does not ask at all.

For supporters, "Manage" opens the customer portal at `license.noforgetti.com/portal`. You sign in with the email address you bought with. If a support package runs out, the card says so, everything keeps working, and "Renew" opens the page with the packages.

## A licence file from IT

IT can place the licence file for all users of a computer at `C:\ProgramData\Noforgetti\license.json`, on a Mac at `/Library/Application Support/Noforgetti/license.json`. The card then says "Provided by your IT" and has no buttons. If it has run out, "Copy a note for IT" puts a message on the clipboard. The steps for IT are in [Deploy Noforgetti in your organisation](/deploy/).

# Privacy

The loom app for iPhone, and loom's push relay. Updated 8 December 2026.

loom is made by Aaen Studios. Aaen Studios collects nothing about you through loom: there's no account with Aaen Studios, no analytics, no tracking and no ads.

Usage counts are off unless you turn them on. With them on, your instance sends a few counts once a day, with no ID and nothing about you, and loom.rip keeps only each day's totals. [What loom counts](counts.md) lists every field, and what loom.rip counts of downloads.

## Your instance

Everything you do in loom goes to the loom instance the app is connected to: your chats, your agents, files, pictures, voice, secrets and settings. An instance runs on a server or a computer you choose, and whoever runs it, you or the person who invited you, holds that data and decides what happens to it. Aaen Studios doesn't run your instance and can't see what's on it.

The agent programs and services your instance connects to, such as an AI model's provider or an MCP server, get what your agents send them, under their own privacy policies. Your instance also reads loom's releases from GitHub, and components from loom's component shop at shop.loom.rip when you browse or install them, which see its IP address.

Your account is on the instance. Its owner can remove it, with everything of yours on it.

## On your phone

The iPhone app keeps a copy of your chats, so they open quickly and offline, and its sign-in, in the app's own storage and the keychain. Deleting the app removes them.

## Apple

- **Updates.** The iPhone app asks the App Store which version of loom it has (`itunes.apple.com/lookup`), with the app's bundle ID and your region, to tell you when a newer one is out.
- **Notifications.** With notifications on, the app gets a push token from Apple and gives it to your instance, which sends your notifications through Apple's push service.
- **Crash reports.** Apple shares crash reports with Aaen Studios only if you've turned on Share with App Developers in your iPhone's settings.

Apple's own privacy policy covers these.

## The push relay

Instances send iPhone notifications through loom's push relay, which Aaen Studios runs at push.loom.rip, unless their owner turns it off or uses a relay or Apple key of their own. Then:

- The app seals your phone's push token so only the relay can open it. Your instance never sees it.
- Your instance encrypts each notification so only your phone can read it. The relay and Apple see only that something is new.
- The relay passes each notification to Apple and forgets it. It keeps no tokens, no notifications and no record of what it sent. It sees your instance's IP address while a request comes in, and keeps a count of each instance's notifications for an hour, in memory, to limit how many it sends.

## Children

loom isn't meant for children under 13.

## Changes

This page says when it last changed. A change that matters is noted in the release notes.

## Contact

[hi@aaen.studio](mailto:hi@aaen.studio)

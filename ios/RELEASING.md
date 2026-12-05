# Releasing the iPhone app

CI builds, signs and uploads the iPhone app ([`.github/workflows/iphone.yml`](../.github/workflows/iphone.yml)), and talks to App Store Connect through its API ([`scripts/appstore.calx`](../scripts/appstore.calx)). No Mac is needed after the setup below, which runs on Linux.

## What CI does

- **A push to main** that changes the app (its code, the core, the server or the design) uploads a build for TestFlight's internal testers, who get it without a review. Its version is the next patch after the newest release: 0.7.1 while v0.7.0 is the newest tag, so TestFlight is always ahead of the App Store.
- **A tag `vX.Y.Z`** uploads that release's build, which goes to the internal testers and to TestFlight's public group, Friends ([below](#testflights-public-link)). Once App Store Connect has processed it, CI sends that build to App Review with What's New from `release-notes/X.Y.Z.md` and the page's words from [`store/`](store/README.md). An approved release goes out on its own.
- **Run by hand with `friends`** (`gh workflow run iphone.yml -f what=friends`), main is built and sent to Friends too.
- **One review at a time.** A newer tag takes the place of a release that's waiting for review or in review, which is cancelled. While a release is approved and on its way out, the next waits.
- **Every six hours** CI looks at App Review again, and sends the newest release once nothing is ahead of it. `gh workflow run iphone.yml -f what=review` looks now.
- **App Review off.** With the repository variable `LOOM_APP_REVIEW` set to `off` (`gh variable set LOOM_APP_REVIEW --body off`), nothing goes to App Review: a tag still goes to the internal testers and Friends. `gh variable delete LOOM_APP_REVIEW` turns it on again, and the next six-hourly look sends the newest release.
- **Pull requests** don't run it, as they never wait on macOS runners. A change to how the app is built shows in the next TestFlight build from main, and the app's own build and tests run in the nightly full run (`full.yml`), which `gh workflow run full.yml --ref <branch>` starts on a branch.

Each build's number is the workflow's run number and attempt (`57.1`), so it's unique and rising. CI sets it and the version with `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION`.

### Signing

The app's Release build is signed by hand ([`signing.yml`](signing.yml)) with loom's own Apple Distribution certificate, which CI keeps as a secret, and an App Store profile for each bundle ID, which `appstore.calx sign` makes through the API when there isn't a good one and installs. This was chosen over the alternatives because:

- **fastlane match** needs Ruby, a second private repository or a bucket for the certificates, and a passphrase for it.
- **Xcode's automatic signing** on CI makes a new development certificate on each fresh runner, until Apple's limit refuses more.

The certificate lasts a year. CI warns 30 days before it ends: run the setup (step 2) again, then revoke the old one at [Certificates](https://developer.apple.com/account/resources/certificates/list).

### Secrets

| Secret | What it is | Set by |
|---|---|---|
| `APPLE_API_KEY` | The App Store Connect API key, the `.p8` file's text | setup, or the Mac's set-secrets script |
| `APPLE_API_KEY_ID` | Its key ID | the same |
| `APPLE_API_ISSUER_ID` | Its issuer ID | the same |
| `LOOM_IOS_CERT` | The Apple Distribution certificate and its key, a `.p12`, in base64 | setup |
| `LOOM_IOS_CERT_PASSWORD` | The `.p12`'s password | setup |
| `LOOM_IOS_CERT_ID` | The certificate's ID on App Store Connect | setup |
| `LOOM_BETA_REVIEW` | What Beta App Review needs for the public group: a contact and a demo account, as JSON | Elliot, from a file ([below](#testflights-public-link)) |

The Mac app's notarizing uses the same API key ([release.yml](../.github/workflows/release.yml)). Without these secrets, iphone.yml says so and builds nothing.

## Setting it up

Once, by Elliot. Steps 1 to 4 take about ten minutes.

1. **The API key.** If you made the `loom CI` key for the Mac app's notarizing, use that one and skip this step. Otherwise, at [App Store Connect → Users and Access → Integrations → App Store Connect API](https://appstoreconnect.apple.com/access/integrations/api), under **Team Keys**, choose **+** (the first time, **Request Access** and accept the terms). Name it `loom CI`, give it **Admin** access, and choose **Generate**. Choose **Download** beside it: Apple gives the file only once. Note the **Key ID** beside it and the **Issuer ID** above the table. Admin is needed because only an Admin can make the distribution certificate and the profiles.

2. **Setup.** On your computer, signed in to gh (`gh auth status`), from loom's folder:

   ```sh
   calx scripts/appstore.calx setup ~/Downloads/AuthKey_<KEY ID>.p8 --issuer <ISSUER ID>
   ```

   It registers the bundle ID `no.aaenz.loom` with push notifications, makes the distribution certificate with openssl, and gives CI the six secrets above with `gh secret set`. It prints none of them, and the certificate's key is kept only in the secret. It ends with `set the secret LOOM_IOS_CERT_ID` and what to do next.

3. **The app.** At [App Store Connect → Apps](https://appstoreconnect.apple.com/apps), choose **+** → **New App**:
   - Platforms: **iOS**
   - Name: the name on the App Store, which has to be one no other app has. "loom" is taken, so something like `loom.rip` or `loom agents`. It can change until the first review. The name under the icon on the phone stays "loom".
   - Primary Language: **English (U.S.)**
   - Bundle ID: **loom - no.aaenz.loom**, which setup registered
   - SKU: `loom-ios`
   - User Access: **Full Access**

4. **TestFlight.** In the app, open **TestFlight**, choose **+** beside **Internal Testing**, name the group `loom`, keep **Enable automatic distribution** on, and choose **Create**. Under **Testers**, choose **+** and add yourself. On your iPhone, install [TestFlight](https://apps.apple.com/app/testflight/id899247664) and open the email invite with that Apple Account.

5. **The first build.** `gh workflow run iphone.yml --repo aaen-studios/loom`, or push to main. About 25 minutes later TestFlight on your phone offers loom. `gh run list --workflow iphone.yml --repo aaen-studios/loom` shows how it's going.

6. **Push from your instance.** At [Certificates, Identifiers & Profiles → Keys](https://developer.apple.com/account/resources/authkeys/add), name a key `loom push`, check **Apple Push Notifications service (APNs)**, choose **Configure**: Environment **Sandbox & Production**, Key Restriction **Team Scoped (All Topics)**, **Save**, **Continue**, **Register**, then **Download**. Your Team ID is under [Membership details](https://developer.apple.com/account#MembershipDetailsCard). Copy the file to your server, and there:

   ```sh
   sudo loom push key AuthKey_<KEY ID>.p8 <KEY ID> <TEAM ID> no.aaenz.loom --data /var/lib/loom
   rm AuthKey_<KEY ID>.p8
   ```

   The running instance uses it from its next notification, and `sudo loom status --data /var/lib/loom` says push is on. TestFlight's and the App Store's builds take production push. Other people's instances reach their phones through the push relay instead (docs/architecture.md, "The push relay"), once it runs at push.loom.rip.

## TestFlight's public link

`calx scripts/appstore.calx beta` keeps an external TestFlight group, **Friends**, whose public link (`https://testflight.apple.com/join/…`) takes up to 100 people. It sets the test information from [`store/`](store/README.md) (`beta-description.txt`, `what-to-test.txt`, the marketing address, and the privacy policy), puts a build in the group, and sends it to Beta App Review. Apple reviews the first build of each version, usually within a day; the link takes people once a build is approved. CI runs it for each tag and for `gh workflow run iphone.yml -f what=friends`, and `calx scripts/appstore.calx status` says the link and how each build stands. The internal group gets every build as before.

Beta App Review needs a person to contact and an account to sign in with, which only Elliot has. They're kept in the secret `LOOM_BETA_REVIEW`, never in the repository. Once:

1. An account for the reviewer on an instance that's up, which signs in with a password and has an agent that answers, such as one made with `sudo loom user add appreview --data /var/lib/loom` on your server.
2. Fill in the file, which stays on your computer:

   ```json
   {
     "first_name": "",
     "last_name": "",
     "email": "",
     "phone": "+47 …",
     "feedback_email": "",
     "demo_server": "https://…",
     "demo_user": "appreview",
     "demo_password": ""
   }
   ```

   `email` and `phone` are for Apple to reach you; `feedback_email` is shown to testers.
3. `gh secret set LOOM_BETA_REVIEW --repo aaen-studios/loom < beta-review.json`

## Before the first review

CI sends the first tag to App Review, but App Store Connect refuses it until the app's page is filled in, and says what's missing in the run's log. Once, on [App Store Connect](https://appstoreconnect.apple.com/apps), in the app:

- **App Information:** Subtitle; Category (Productivity); Content Rights; Age Rating, where agents that browse the web and write what they like are "Unrestricted Web Access" and user-generated content; and the Privacy Policy URL, [site/docs/privacy.md](../site/docs/privacy.md) until loom.rip has a page for it.
- **Pricing and Availability:** Free, every country.
- **App Privacy:** "Data Not Collected", as the privacy policy says: what the app sends goes to the person's own instance, which the developer can't reach.
- **The version's page:** screenshots for the 6.9" iPhone (1320 × 2868), at least three; the copyright (`2026 Aaen Studios`); and **App Review Information**: your contact details, and since the app needs an instance to sign in to, a demo instance's address with an account for the reviewer, and a note on how to add the phone. The description, keywords and URLs come from [`store/`](store/README.md).

App Review also asks for these, which the app doesn't have yet:

- **A demo for the reviewer:** an instance they can sign in to, with an agent that answers, or a demo mode in the app ([LOO-764](https://acta.aaenz.no/aaen-studios/loom#LOO-764)).
- **Reporting AI replies:** a way to report a reply as offensive, which generative AI apps need ([LOO-762](https://acta.aaenz.no/aaen-studios/loom#LOO-762)).
- **Deleting your account in the app:** the instance has `account.delete`, but the iPhone has no button for it yet ([LOO-763](https://acta.aaenz.no/aaen-studios/loom#LOO-763)).
- **Screenshots** ([LOO-767](https://acta.aaenz.no/aaen-studios/loom#LOO-767)) and **the privacy policy on loom.rip** ([LOO-766](https://acta.aaenz.no/aaen-studios/loom#LOO-766)).

---
title: Configure organization sign-in
order: 33
group: Administrators
previous: admins
---
# Configure organization sign-in

## Sign-in without a VPN

Give users one Furnish address, such as `furnish.myorg.tld`, to access private collections without a VPN. They add the address in **Collections** and sign in with their work account in the browser.

[Deploy a reverse proxy](endpoint.md) to expose only the required endpoints. The Git server stays on your internal network.

The address serves a description at `https://furnish.myorg.tld/.well-known/furnish.json`:

```json
{
  "name": "Acme",
  "issuer": "https://login.myorg.tld/realms/myorg",
  "clientId": "furnish",
  "collections": [{ "name": "acme", "url": "https://furnish.myorg.tld/git/acme.git" }],
  "branding": { "name": "Acme Apps", "accent": "#c2410c" },
  "autoInstall": ["acme/vpn"]
}
```

### Register a public OpenID Connect client

Use the authorization code flow with PKCE. Furnish is a public client and holds no client secret. It stores sign-in credentials in the operating system’s credential store, renews the session and sends the ID token only to the configured endpoint.

Both the endpoint and identity provider must use HTTPS. Check that the issuer in `/.well-known/openid-configuration` matches `issuer` in `furnish.json` exactly. If you change the issuer or client ID, users must sign in again.

### Plan changes to the discovery document

Furnish refreshes `furnish.json` on each full collection update. These run at launch if enabled, on the configured schedule, through **Update all** or with `furnish collection update`. If the endpoint is unavailable or the new document fails validation, Furnish keeps the last valid document. Users can run a collection update to see validation errors.

| Change | Effect on devices |
|---|---|
| Add a collection | Users who added the endpoint receive the collection and any setup questions. Supply `parameters` to prefill answers. For a policy-managed endpoint, new collections become presets. |
| Reuse an existing name | A preset or a user collection with a different URL takes precedence. Furnish reports the conflict during the update. |
| Relist a collection a user removed | Furnish respects that choice. The user can add the endpoint again to restore the collection. |
| Stop listing a collection | Furnish keeps the checkout and installed apps. Endpoint defaults stop applying and a preset becomes removable. Updates fail when the endpoint stops serving the repository. |

### Enforce access through policy

Set `"endpoints": ["furnish.myorg.tld"]` in [device policy](policies.md) to make the endpoint’s collections presets. With `"usersCanAdd": false` in `collections`, users can add only approved endpoints. Furnish ignores any other endpoints they previously added.

Endpoint settings supply defaults only for the collections listed in `furnish.json`. Only device policy can lock settings. Policy takes precedence if both sources set a value.

| Field | What it may set |
|---|---|
| `autoInstall` | apps of its own collections (`acme/vpn`) |
| `parameters` | values for its own collections and their apps |
| `settings` | `startAtSignIn`, `updateOnLaunch`, `updateIntervalMinutes`, `loadAwareUpdates`, `reporting`, `reportHostname`, `language` and `fallbackLanguage` for everything; `checkoutDepth`, `blobsOnDemand`, `fallback`, `fallbackMaxAgeDays` and `chooseVersion` for its own collections. Furnish ignores other keys, such as `selfUpdate`. Give a value plainly (`"reporting": "errors"`) or in the policy's form (`{ "value": "errors" }`, where Furnish ignores `locked`). A value that isn't valid for its setting is ignored and the address's other settings still apply; `furnish settings` names what it ignored, and so does the app at the top of its Settings page. |
| `branding` | the app's name and colors, and a logo and tray icon from its own collections. Only one address brands the app: the first one the policy lists that has `branding`; without addresses in the policy, the first address the user added. |

An address the user added doesn't count as owning a collection the policy presets, or a collection of the user's that comes from another URL.

## Onboarding links

A link like `furnish://add?endpoint=furnish.myorg.tld`, for example in an onboarding email, opens Furnish and asks before adding anything. The dialog shows the address, where users sign in (the identity provider's host), the apps the address installs right away, whether it turns reports on, and whether it changes the app's name and colors. Links only add Furnish addresses, never Git URLs or folders. `furnish collection add furnish.myorg.tld` prints the same before signing in.

For app and kit actions, see [Share an app or kit](using.md#share-an-app-or-kit).

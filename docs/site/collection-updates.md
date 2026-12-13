---
title: Roll out collection revisions
order: 32
group: Administrators
previous: admins
---
# Roll out collection revisions

Choose how quickly managed devices receive catalog changes. Use a branch for a pilot group and a release tag pattern for production. Review the proposed revision on a test device before you publish a matching tag.

A collection revision controls the app definitions. [Package version requirements](versions.md) control which software versions those definitions can install.

## Release branches and tags

Each collection follows its remote’s default branch until a tracking rule selects another branch or a set of release tags. A named branch follows every new commit on that branch. Tag tracking lets you merge changes throughout the week and publish them to users by tagging the release commit.

To publish stable releases such as `v1.4.0` and `v1.10.2`, put a tracking rule on the preset in the machine policy:

```json
{
  "collections": {
    "preset": [{
      "name": "acme",
      "url": "https://github.com/acme/it-apps.git",
      "tracking": { "mode": "tag", "pattern": "^v[0-9]+[.][0-9]+[.][0-9]+$", "order": "version" }
    }]
  }
}
```

For a staging collection, use `{ "mode": "branch", "name": "staging" }`. Use `{ "mode": "default" }` to follow the remote’s default branch explicitly. Patterns use Rust regular expressions against the short tag name, such as `v1.4.0`. Anchor the pattern with `^` and `$` to match the entire name.

When several tags match, choose how Furnish ranks them.

| `order` | Which tag wins |
| --- | --- |
| `version` (default) | The highest semantic version at the end of the tag name. For example, `v1.10.0` wins over `v1.10.0-rc.2` and `v1.9.9`. Versioned tags take precedence. Other names use natural ordering, so `build-10` follows `build-9`. |
| `newest` | The latest tagger date for an annotated tag or commit date for a lightweight tag. A newly published patch for an older release can win. Equal dates use version ordering. |

Furnish caches tag dates by Git object ID. The first date-based check may download tag and commit metadata for multiple releases. Older Git servers that only serve static files can require downloading the matching tags’ history and file contents. Git records when an annotated tag was created. Use annotated tags if you want to release an existing commit today and have today count as its release date.

Endpoint administrators can put the same `tracking` object in an individual `collections` entry in `furnish.json`. Users who add the endpoint themselves can override its default for their personal checkout. A machine-policy preset, including a collection from an endpoint named in policy, uses the organization’s rule for its shared checkout. Its tracking control is locked. For a personal collection, administrators can supply a default or a lock through `collectionSettings.<name>.tracking`, using the existing `value` and `locked` fields.

The rule applies to the first checkout, update notifications and manual or automatic updates. A missing branch or a pattern with no matching tag produces an error and an existing checkout stays usable. Collections that require signed commits still verify the selected commit, including the commit an annotated tag points to. With trusted keys configured, the selected revision must also descend from the installed revision. Publish maintenance lines as separate collections if their histories diverge.

## Review a candidate before publishing a stable tag

On a personal review checkout at the production release, compare a staged branch without changing the configured update source or checkout:

```sh
furnish collection update work --dry-run --branch staging
```

For a particular tag, use an anchored selector such as `--tag-pattern '^v1[.]5[.]0-rc[.]1$'`. Furnish fetches the Git objects it needs, compares both versions’ declarations and identifies steps with changed file inputs. It leaves app installations and the working tree in place. The comparison shows collection definitions for this release pair, so a local app hold, an option or a host condition may give an individual device a different plan.

Machine-managed collections and collections with locked tracking compare against the organization’s selected ref. An administrator can configure a separate staging preset to review its updates under the same signature policy. After publishing the tag, `furnish collection update work --dry-run` shows the release the production checkout would adopt. Pass its two full commit IDs to `furnish collection update work --reviewed CURRENT CANDIDATE` to guard against changes since the review.

## Disk use and earlier versions

Each device keeps a local Git checkout of each collection. Set defaults in `settings` and overrides in `collectionSettings`. A collection-specific value takes precedence even if the global setting is locked.

| Setting | Default | Meaning |
|---|---|---|
| `blobsOnDemand` | `true` | Download file contents only when needed: installer files (`.msi`, `.deb`, …) when an app that uses them is installed, earlier versions when Furnish falls back to one. The copy holds the history's commits and file lists, which are small. |
| `checkoutDepth` | `0` | Commits of history to keep; `0` keeps all. With `1`, nothing older than the current version is available to fall back to. |
| `fallback` | `"ask"` | After a failed install or update: `"ask"` offers the app's previous version, `"automatic"` installs it, `"off"` does neither. |
| `fallbackMaxAgeDays` | `0` | Fall back only to versions at most this many days older than the failing one, and offer only such versions to choose from; `0`: any age. |
| `chooseVersion` | `true` | Users can install any earlier version of an app from the history kept, and Furnish keeps the app there. |

### Recover from a failed deployment

Fallback becomes available only after the current installation fails on that device. Furnish first looks for the last successful revision. If none is available, it tries the app definition immediately before the latest change. The app stays at that revision until its definition changes again.

Set `fallback` to `off` to prevent recovery to an earlier revision, or restrict its age with `fallbackMaxAgeDays`.

### Allow users to select a revision

With `chooseVersion` enabled, **Versions** and `furnish versions <app>` list commits that changed the app definition, grouped by date, with declared package versions where available. A user-selected revision stays pinned across collection updates. Users can select another revision or return to the current one.

Both fallback and manual selection respect history depth, age limits, trusted signing keys and [required package versions](versions.md#required-versions). Furnish excludes revisions that cannot meet a requirement. If a security update becomes mandatory, Furnish uses the selected revision when it offers a valid target and the current revision otherwise.

Set `chooseVersion` to `false` to prevent manual selection through the desktop app, CLI and service. Existing manual selections follow the collection while the setting is off. The separate `fallback` policy still applies. Lock the setting in device policy.

```json
{ "collectionSettings": { "acme": { "chooseVersion": { "value": false, "locked": true } } } }
```

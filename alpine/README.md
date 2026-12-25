# Alpine Remote jump client

This fork builds RustDesk as **Alpine Remote**: an incoming-only support client with the
Alpine Remote servers built in. People using it can be helped, but can't connect out,
change settings, use an address book or sign in.

The settings live in `custom.json` and are compiled in (see `load_custom_client` in
`src/common.rs`). They are applied the same way RustDesk applies a signed `custom.txt`:

- `app-name`: the product name (also used for the install folder, service and config folder)
- `conn-type: incoming`: the small "receive support only" window
- `disable-settings`, `disable-ab`, `disable-account`: hide those parts
- `override-settings`: ID/relay server, key and API server, which can't be changed in the app

A Windows file name of the form `AlpineRemote--<config>.exe` still overrides the API URL, which
the portal uses to tie a download to a support invitation.

Build: Actions → **Flutter Nightly Build** → Run workflow. The Windows exe is published to the
`nightly` release of this fork (unsigned unless signing secrets are configured).

## Keys built into the client

- `alpine-cmd-key`: the portal's public key for commands and tickets. Several keys can be listed,
  separated by commas, so the key can be replaced without a gap.
- `alpine-release-key` (optional): the public key for releases. When it is set, a device only installs
  an update that this repository's build pipeline has signed, whatever the portal says.

### Turning on signed releases

The order matters; the build stops with an error if the two halves don't match.

1. Open `alpine/release-key.html` in Edge or Chrome and make a key pair.
2. Add the secret key as the repository secret `ALPINE_RELEASE_KEY`. From the next build, releases are signed.
3. Put the public key in `custom.json` as `"alpine-release-key"` and push. Devices running that build
   (and later ones) refuse unsigned updates.

If the secret key is lost, devices can only be updated by reinstalling, so keep a copy in the password
vault. To replace the key, first ship a build listing both public keys, then change the secret.

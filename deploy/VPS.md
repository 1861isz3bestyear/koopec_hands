# Deploy Koopec to the VPS

Deployment is manual. After the one-time setup, run this command on the VPS:

```bash
cd ~/koopec_hands && bash deploy/from-source.sh
```

The script fast-forwards the checkout from GitHub with `git pull --ff-only origin master`,
builds the pulled revision locally, and uses sudo to activate `koopec.service`.
The current service keeps running during compilation. The installer checks the
new process and restores the previous release if activation fails. GitHub Actions
exercises this path on disposable Debian 11 and 12 systemd hosts.

## One-time setup

1. On a Debian 11 or 12 VPS booted with systemd, install the build and deployment tools:

   ```bash
   sudo apt-get update
   sudo apt-get install -y build-essential ca-certificates curl git sudo util-linux
   ```

2. As the deployment account, install rustup and clone the repository. For a
   private repository, configure read-only Git access from the VPS first (for
   example, a GitHub deploy key and verified GitHub host key).

   ```bash
   curl -fsSLo /tmp/koopec-rustup.sh https://sh.rustup.rs
   sh /tmp/koopec-rustup.sh -y --default-toolchain none
   rm /tmp/koopec-rustup.sh
   git clone --branch master git@github.com:1861isz3bestyear/koopec_hands.git ~/koopec_hands
   ```

   Keep this checkout clean and dedicated to deployment. Rustup reads the
   repository's pinned toolchain. Allow enough space for a release build in
   the deployment account's temporary directory. Each build removes its
   temporary Cargo target directory on exit. The checkout, toolchain, Cargo
   dependency cache, installed releases, and service state persist.

## Verify and roll back

On the VPS, inspect the active release and follow live status:

```bash
readlink /opt/koopec/current
systemctl is-active koopec.service
sudo journalctl -u koopec.service -f -o cat
```

Closed bars are stored in `/var/lib/koopec/oscillators.sqlite`. A successful
deployment checks the service process. Confirm feed activity from live status.

To roll back, list installed revisions with `ls /opt/koopec/releases`. From a
trusted copy of this repository on the VPS, run:

```bash
sudo bash deploy/activate.sh rollback FULL_PREVIOUS_REVISION
```

The next manual deployment selects the pulled master revision.

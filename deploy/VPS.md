# Deploy Koopec to the VPS

Deployment is manual. After the one-time setup, run this command on the VPS:

```bash
koopec-deploy
```

The script fast-forwards the checkout from GitHub with `git pull --ff-only origin master`,
builds the pulled revision locally with one Cargo job, and uses sudo to activate `koopec.service`.
The current service keeps running during compilation. The installer checks the
new process and restores the previous release if activation fails. GitHub Actions
exercises this path on disposable Debian 11 and 12 systemd hosts.

## One-time setup

On a Debian 11 or 12 VPS running systemd, sign in as the deployment account.
Use the public HTTPS remote with Git and run setup as the deployment account with sudo access.

```bash
git clone --branch master https://github.com/1861isz3bestyear/koopec_hands.git ~/koopec_hands && bash ~/koopec_hands/deploy/bootstrap.sh
```

For an existing clean, dedicated master checkout, switch to HTTPS and run setup once:

```bash
cd ~/koopec_hands &&
git remote set-url origin https://github.com/1861isz3bestyear/koopec_hands.git &&
git pull --ff-only origin master &&
bash deploy/bootstrap.sh
```

Setup installs `/usr/local/bin/koopec-deploy` for this checkout. Run it from
any directory as the deployment account after merging a release.

Setup installs build dependencies, installs rustup if needed, and starts the
normal deployment. On Debian 11 it uses the signed Bullseye archive for its apt
commands. Debian 12 uses the VPS's configured repositories. Allow space for the
release build in the deployment account's temporary directory.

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

## Automated feed checks

Each successful deployment installs the monitor and enables its systemd timer.

The first check runs after ten minutes, then every five minutes. It fails if
the bot is inactive, the database cannot be read, or the latest closed Binance
BTCUSDT five-minute book imbalance bar is missing, future-dated, or over ten
minutes old. Each result goes to the journal. Run a check immediately with
`sudo systemctl start koopec-feed-health.service`. Read results with
`sudo journalctl -u koopec-feed-health.service -n 20 --no-pager`.

Run `koopec-status` over SSH for live imbalance, the latest closed five-minute
mean and its RSI. Press Ctrl+C to leave the viewer. Use `koopec-status --once`
for one reading. Feed status becomes stale after ten seconds without a fresh
market update. Both commands run as your normal user.

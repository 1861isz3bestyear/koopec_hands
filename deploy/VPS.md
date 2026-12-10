# Deploy Koopec to the VPS

After a push to master passes the Debian oscillator checks, GitHub Actions builds
the tested commit for Debian 12 amd64 and installs it as `koopec.service`.
The VPS needs SSH on port 22, Bash, tar, flock, sudo, and systemd. The build runs
on GitHub, so the VPS needs neither a Rust installation nor a repository checkout.

## One-time setup

1. Generate a dedicated SSH key pair. Install the public key in the deployment
   account's `~/.ssh/authorized_keys` on the VPS.
2. Configure that account to run the installer as root through noninteractive
   sudo. The workflow runs `sudo -n bash ./activate.sh install ...` in its upload
   directory. Privilege to execute this uploaded script is root-equivalent.
3. In repository Settings → Environments, create `production` and restrict
   deployment branches to `master`. Set environment variables `VPS_HOST`
   (hostname or IPv4 address) and `VPS_USER` (SSH account).
4. Add environment secrets `VPS_SSH_KEY` (the complete private key, usable in
   batch mode) and `VPS_KNOWN_HOSTS` (the SSH known_hosts line for that exact
   host). Obtain the host public key from the VPS console or verify its fingerprint
   there before saving the entry.
5. Merge the workflow into the default branch, master. The passing push workflow
   for that commit triggers the first deployment. Subsequent merges deploy
   automatically. To retry a failed deployment, re-run the failed deployment job.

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

A later successful master deployment selects its own revision again.

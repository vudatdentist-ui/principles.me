# Release protections and PostgreSQL recovery

## Release workflow

The [main ruleset](https://github.com/vudatdentist-ui/principles.me/rules/28995349) requires an up-to-date pull request, resolved review threads and seven passing GitHub Actions checks. It blocks branch deletion and force updates. A disposable-branch trial rejected a genuine fast-forward without the checks and PR. [PR #106](https://github.com/vudatdentist-ui/principles.me/pull/106) then merged through the active rule.

Agents can propose changes and collect CI evidence. Before granting unattended access, assign an independent owner for workflow, harness and policy changes. Repository administrator credentials can still edit the ruleset, and a pull request can modify the code CI runs. Keep those credentials outside the agent runtime.

## Off-VPS PostgreSQL recovery

The 2026-12-08 drill created Restic snapshot `cd7802d43195` and transferred only the encrypted repository archive to a Windows recovery directory outside the VPS. Windows Restic checked every pack using the locally held DPAPI recovery key. A fresh Docker PostgreSQL instance without network access restored from that copy and verified the workspace table and 11 migration records. Restore took 2 seconds after snapshot selection, excluding operator access and archive transfer.

This is a point-in-time PostgreSQL backup. Deployment configuration, OAuth credentials, application secret keys and the PrinciplesRAG index have their own recovery paths. Keep the backup password in independent recovery custody. The Windows DPAPI copy is usable by the Windows account that created it.

### Activate the nightly Drive copy

1. As the VPS operator, authenticate a dedicated `backup_drive` Google Drive remote with permission to create and update its own files. Use a root-only config at `/etc/principles-backup/rclone.conf`. Keep the Library import's read-only remote separate. Never use the public release directory.
2. Install the script at `/usr/local/lib/principles-backup/principles-db-backup.sh` and the systemd files under `/etc/systemd/system`. Provide the root-only password file `/etc/principles-backup/restic-password`.
3. Initialize the dedicated encrypted repository once with `RCLONE_CONFIG=/etc/principles-backup/rclone.conf` and `RESTIC_PASSWORD_FILE=/etc/principles-backup/restic-password` using `restic -r rclone:backup_drive:PRINCIPLES_PRIVATE_BACKUPS/postgres init`.
4. Run `systemctl daemon-reload` and `systemctl start principles-db-backup.service`. Verify a snapshot and run `infra/backup/check-offsite-restore.sh` with an independently recovered `RESTIC_PASSWORD_FILE`.
5. Enable `principles-db-backup.timer` only after the restore passes. It runs daily at 02:30 Bangkok time. Check service errors and alert on snapshot age over 26 hours. Decide who owns this alert and retention before relying on the schedule for production recovery.

The Windows drill verified a single independent snapshot. The initial Drive credential returned insufficient scopes, so it could not create an encrypted repository or run a daily backup.

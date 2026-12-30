# Releasing

1. Check that CI is green on `main`.
2. Choose the version. While it starts with 0, a change that breaks the API raises the minor number and the rest raises the patch number.
3. Set it in `[workspace.package]` of `Cargo.toml` and run `cargo check` to update `Cargo.lock`.
4. In `CHANGELOG.md`, rename "Unreleased" to the version with today's date. Update the version in `README.md`.
5. Commit as `chore: release 0.2.0` and push.
6. Rehearse, then publish. A published version cannot be changed or deleted.

   ```bash
   cargo publish -p ruxtui --dry-run
   cargo publish -p ruxtui
   ```

7. Tag the commit and create the GitHub release with the text of the changelog.

   ```bash
   git tag -a v0.2.0 -m "ruxtui 0.2.0"
   git push origin v0.2.0
   gh release create v0.2.0 --title 0.2.0 --notes-file notes.md
   ```

8. In `ruxtui-website`, run `pnpm sync` and publish the site.

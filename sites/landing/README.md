# Ecky landing deployment

The default build includes no analytics client. A hosting deployment can supply
`ANALYTICS_CLIENT_URL`, `ANALYTICS_PROJECT` and `ANALYTICS_BROWSER_TOKEN` as
Docker build arguments or environment variables for `npm run build`. The client
is an external HTTPS script; only a public browser credential belongs here.

Set `ANALYTICS_ORIGIN` on the container to the exact external origin permitted
for scripts and collection. The nginx entrypoint expands this setting in its
configuration template. The download page fetches public release metadata from
`api.github.com`. Keep deployment values outside this repository.

## Mac installer

`/download/` is part of the landing build. It links to the latest published
release with an uploaded `Ecky-CAD-<tag>-darwin-arm64.dmg`. Publishing a new
installer in GitHub does not require redeploying the website.

Merge the Release Please pull request to tag a new version and run the Release
workflow. To rebuild an existing tag, run `gh workflow run release.yml -f
tag=vX.Y.Z`. Add `-f macos_only=true` to rebuild only the Mac installer. The
Mac job ad-hoc signs the app, checks the arm64 executable and disk image, and
uploads the DMG and app archive to GitHub Releases. Current Mac bundles do not
use Apple notarization.

Run `npm run test:unit` for build configuration tests and `npm run build` to
verify the landing bundle.

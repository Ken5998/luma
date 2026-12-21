# Luma website

Static landing page for https://luma.ksmvc.ch. No npm dependencies or build step.
The canvas is a browser sketch of the renderer, not the Rust fluid simulation:
lines follow a layered-noise flow on springs and take their color from their
direction, with pacing close to the real screensaver at 100% speed.
The hero shows it on a PC monitor: a stylized Windows desktop goes idle, counts
down and gives way to the screensaver; pointer movement or a tap wakes it again.
`og-image.jpg` (1200×630) is the link preview for social and chat apps. Refresh
it when the tagline or the hero changes.

## Publish with GitHub Pages

1. In repository Settings > Pages, select **GitHub Actions** as the source.
2. Set **Custom domain** to `luma.ksmvc.ch` and save.
3. At the DNS provider create a CNAME record: `luma` -> `ken5998.github.io`.
4. Once GitHub's DNS check and certificate provisioning complete, enable **Enforce HTTPS**.
5. Publish the stable release before deploying its version text, then push to
   main or run the workflow manually. The workflow builds and tests the Windows
   ZIP before publishing the site. Both download buttons open the GitHub
   `releases/latest` page, where users choose MSI or ZIP and read release notes.
   The page also includes the known MSI uninstall rollback limitation.
   Documentation-only changes never replace a released download.

The site offers MSI or ZIP through the GitHub release page, with no direct asset
download links. The old Inno EXE is withdrawn. Keep the version text and known
issue note aligned with the current stable release. GitHub releases/latest must
resolve a published stable release before the site is deployed.

The CNAME file documents the intended domain, but custom workflows still require
setting the domain in GitHub Pages settings. Do not point the DNS CNAME at a URL
or at `ken5998.github.io/luma`.

Documentation: https://docs.github.com/en/pages/configuring-a-custom-domain-for-your-github-pages-site/managing-a-custom-domain-for-your-github-pages-site

Google Fonts supplies the typefaces; system fonts are used if unavailable.
The page respects reduced-motion preferences and pauses its canvas when hidden.

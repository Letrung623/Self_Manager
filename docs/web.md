# Download page

Plain HTML, CSS and JS, served by Cloudflare Pages at https://self-manager-1a3.pages.dev.

- The page reads `releases/latest` from the GitHub API for the version, sizes and links.
  It picks the first `.exe` and the first `.apk` of the latest release, so a release needs
  both files attached and nothing here changes.
- A push to `main` that touches `webSuport_Self_Manager/` deploys it through `.github/workflows/deploy-web.yml`.
  The workflow needs the repository secret `CLOUDFLARE_API_TOKEN`: a Cloudflare API token
  with only `Account → Cloudflare Pages → Edit` on this account.
- Preview locally: `python -I -m http.server 8790 --bind 127.0.0.1` inside `webSuport_Self_Manager/`.

# Download page

Plain HTML, CSS and JS, served by Cloudflare Pages at https://self-manager-1a3.pages.dev.

```
webSuport_Self_Manager/
  index.html      markup only
  css/wSSM.css    all styles
  js/wSSM.js      theme toggle and the latest-release lookup
  image/logo.jpg  logo and favicon
  image/share.png picture shown when the link is shared (Open Graph, 1200×630)
  _headers        Cloudflare Pages response headers
```

No inline `<style>`, `<script>` or `style=""`: the page's CSP allows styles and scripts only from files.

- The page reads `releases/latest` from the GitHub API for the version, sizes and links.
  It picks the first `.exe` and the first `.apk` of the latest release, so a release needs
  both files attached and nothing here changes.
- A push to `main` that touches `webSuport_Self_Manager/` deploys it through `.github/workflows/deploy-web.yml`.
  The workflow needs the repository secret `CLOUDFLARE_API_TOKEN`: a Cloudflare API token
  with only `Account → Cloudflare Pages → Edit` on this account.
- Preview locally: `python -I -m http.server 8790 --bind 127.0.0.1` inside `webSuport_Self_Manager/`.

## #198 - The page moves to labs.craftydevs.org, and the old address leads there

**Decided.** The page is at https://labs.craftydevs.org/nc2sc/. Each push to `main` still builds and tests it here, and Labs takes the built page by itself ([198-labs-page.md](198-labs-page.md)). GitHub Pages serves one small page instead (`web/moved/index.html`), which sends the browser on.

- **Old links keep working.** With a script the browser goes to the same file, `?query` and `#hash` at the new address. Without one it goes to the start of the page. There is a link too.
- **Strict.** The policy of that page allows its one script, by hash, and nothing else. The host it leads to is fixed, so an address cannot lead anywhere else.
- **Nothing is lost.** The page keeps nothing in the browser, so there is nothing to take along.

**Why.** The tools of CamCraft Labs are at one address, with one menu.

**Dropped.**
- *The full page at both addresses.* Two copies, and people would not know which one is right.
- *A custom domain for GitHub Pages.* It gives a whole host, not a folder of labs.craftydevs.org, and is a setting outside this repository.

**Order.** This may go to `main` only when the new address shows the page. Before that, the old address would lead to nothing.

**Cost to change.** To serve the page here again, `pages.yml` uploads `target/web-page` in place of `target/moved`. The new address must stay, or old links that lead there break.

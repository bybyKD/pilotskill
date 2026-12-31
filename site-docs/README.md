# Website source

The GitHub Pages site is served from `docs/`. Edit the source in `site-docs/`, then regenerate the committed HTML and search index.

~~~sh
python3 scripts/build-docs.py
python3 scripts/build-docs.py --check
python3 scripts/test-site.py
~~~

The generator uses the Python standard library. Pages in `pages/` support level-two and level-three headings, paragraphs, bullet and numbered lists, inline code, bold text, links fenced code blocks using three tildes, and note or warning callouts using `:::note` or `:::warning` followed by `:::`. Add page metadata to `navigation.json` in the desired navigation order.

The routing lab uses recorded output from an isolated synthetic catalog. To refresh it after a routing change, build the CLI and run

~~~sh
cargo build --release --locked
python3 scripts/render-examples.py --binary target/release/pilotskill
python3 scripts/build-docs.py
~~~

The homepage template and shared navigation live alongside the guide sources. Styles and browser behavior live in `docs/site.css`, `docs/docs.css` and the JavaScript files under `docs/`.

Visual refinement adapted from [Unslop by Damir Sokolovsky](https://heydamir.design/unslop), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

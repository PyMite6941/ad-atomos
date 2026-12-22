# Ad Atomos on the web

A Next.js site (Pages Router, static export): the simulation library in `../src/sim`
compiled to WebAssembly (`wasm/`), drawn with three.js. Live at
https://ad-atomos.vercel.app.

```
npm install
npm run dev       # local development server (Next.js)
npm test          # loads the .wasm in Node and runs every preset
npm run build     # static site in out/
npm run preview   # serve out/ with the same security headers as production
npm run wasm      # rebuild public/ad_atomos.wasm after changing src/sim (needs Rust:
                  #   rustup target add wasm32-unknown-unknown)
```

- `pages/index.js` holds the page's markup; `src/main.js` (three.js and the controls)
  starts once it is in the document. `src/tutorial.js` is the guided tour; its steps
  come from `src/sim/tutorial.rs`, shared with the desktop app.
- `public/ad_atomos.wasm` is committed so the site builds without Rust (Vercel has
  none). Rebuild it whenever `src/sim` changes. Sim tests also run here:
  `cd wasm && cargo test --release`.
- The build uses webpack (`next build --webpack`) because Turbopack adds an inline
  startup script, which the Content-Security-Policy would block. Check with
  `npm run build && npm run preview` before deploying.

Deploy: `vercel deploy --prod` from this folder. The site is static: no server code,
no keys, nothing leaves the browser (environments are saved in localStorage or as a
downloaded file). `vercel.json` sets a strict Content-Security-Policy (no inline
scripts or styles; the only allowance is `'wasm-unsafe-eval'`, which WebAssembly
needs), HSTS, no framing, no referrer, and turns off camera, microphone, location and
payment APIs.

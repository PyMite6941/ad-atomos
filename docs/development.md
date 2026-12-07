---
layout: page
title: Development
permalink: /development/
---

## Simulation/rendering boundary

Keep physical rules in `src/sim/`. It uses plain Rust data types, `f64`, and SI
units without Bevy dependencies. Keep `src/app.rs` responsible for drawing,
display-scale conversion, input validation, and UI controls; it should not
reimplement model equations.

When adding a model or parameter:

1. State its units and source or label it as an assumption.
2. Add focused tests for physical behavior, numerical limits, or validation.
3. Keep display transforms outside the model.
4. Update the [model notes]({{ '/models/' | relative_url }}) with assumptions and limits.
5. Update [controls]({{ '/controls/' | relative_url }}) if the user-facing behavior changes.

## Validation

```powershell
cargo fmt --check
cargo test
cargo check --all-targets
```

`cargo test` is the primary check for the plain simulation library. `cargo
check` also verifies the Bevy app and all declared targets.

## GitHub Pages

The website source is this `docs/` directory. The repository's Pages workflow
builds `docs/` with Jekyll and deploys it after pushes to `main` or `master`.
It derives the project-site base path from the repository name, so the theme's
navigation works both on a project site and a `*.github.io` site. In repository
settings, enable **Pages → Build and deployment → GitHub Actions**. The public
site URL is assigned by GitHub after the first successful deployment.

The site uses the standard `minima` Jekyll theme; navigation is configured in
[`_config.yml`](_config.yml).

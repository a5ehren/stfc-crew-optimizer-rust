---
name: rebuild-catalog
description: Rebuilds src/static_catalog/catalog.compact.json from decoded static data
---

Ask the user for:
1. Path to the decoded static data directory
2. Whether to use STFC CDN localization cache (yes/no); if yes, ask for language code (e.g. en, fr, de)

Then run the appropriate command:

Without cache:
```
cargo run --bin build_static_catalog -- <dir> src/static_catalog/catalog.compact.json
```

With cache:
```
cargo run --bin build_static_catalog -- <dir> src/static_catalog/catalog.compact.json \
  --stfc-localization-cache-dir data/stfc-localization-cache \
  --stfc-language <lang>
```

After the build completes, remind the user to review the diff on `src/static_catalog/catalog.compact.json` before committing.

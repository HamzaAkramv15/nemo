# Old configurations (the rule of config compatibility, S-7)

One file per release: the whole `shell.json` as that release wrote it (every key with its default). A test loads every file here with the
current code and checks that nothing a person had set is lost, misread or called a mistake. When a release changes a key (renames it, changes
its type or its range), the code must migrate the old value, and the old file stays here as the proof.

Add the file of a new release with: `nemo-shell config example | grep -v '^\s*//' > shell/data/config-golden/X.Y.Z.json`
(the release script refuses a release without its file).

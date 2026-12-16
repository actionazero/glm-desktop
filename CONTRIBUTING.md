# Contribuer à GLM Desktop

Merci de votre intérêt ! Les contributions sont bienvenues sous forme de
rapports de bug, de suggestions ou de pull requests ciblées.

## Avant de commencer

- Ouvrez une issue pour discuter d'un changement important (architecture,
  dépendance lourde, changement d'interface) avant d'écrire du code.
- Un correctif = un sujet. Évitez les refactorisations hors périmètre.
- Ne joignez **aucun secret** (clé API, jeton, fichier `.env`, base SQLite
  personnelle, capture du trousseau).

## Environnement et setup

Prérequis détaillés dans le [README](README.md#prérequis). En résumé :
Rust (toolchain du dépôt), Node.js ≥ 22, pnpm 12, GTK 3, WebKitGTK 4.1,
libsoup 3 et les outils optionnels d'OCR/voix.

```bash
pnpm install --frozen-lockfile
pnpm check
```

`pnpm check` enchaîne le typecheck TypeScript, les tests Vitest, `cargo fmt
--check`, `cargo clippy --workspace --all-targets -- -D warnings`, les tests
Rust du workspace et les tests E2E Playwright (`pnpm e2e`). Un changement n'est
acceptable que si cette commande est verte. Les tests E2E utilisent le Chrome
système ou Chromium installé par Playwright, avec uniquement des mocks et
services locaux (aucun service externe).

## Conventions

- **Commits** : [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat(scope): …`, `fix(scope): …`, `docs: …`, `chore(release): …`), commits
  atomiques et lisibles. Signez avec GPG (`git commit -S`) si vous disposez
  d'une clé.
- **Versionnement** : [SemVer](https://semver.org/lang/fr/). Les correctifs
  incrémentent `PATCH`, les fonctionnalités compatibles `MINOR`, les ruptures
  `MAJOR`. La version est alignée dans `package.json`,
  `apps/desktop/package.json`, `Cargo.toml`, `tauri.conf.json`, `PKGBUILD` et
  la documentation.
- **Langue et i18n** : interface et documentation en français et en anglais ;
  toute nouvelle chaîne UI doit exister dans les deux dictionnaires de
  `apps/desktop/src/i18n/index.ts` (test d'égalité des clés inclus).
- **Design** : respecter les tokens Graphite Aurora, les dots d'état existants
  et la mise en page testée de 1024 à 1920 px sans débordement.
- **Secrets** : uniquement dans le trousseau système (Secret Service), jamais
  dans SQLite, les logs ou un fichier de configuration. Aucun secret ne doit
  être commité.
- **Sécurité** : la liste noire reste prioritaire ; les approbations et les
  budgets existants ne doivent pas être affaiblis. Le serveur local n'exécute
  jamais d'outil.
- **Migrations SQLite** : une migration par version (`SCHEMA_VERSION`),
  idempotente, testée sur une copie de la base réelle avec sauvegarde
  automatique préalable et restauration vérifiée. Aucun secret en base.
- **Honnêteté** : pas de stub silencieux ; une limite non résolue est
  documentée dans `README.md` et `docs/CHANGELOG.md`.
- **Preuves** : dans le CHANGELOG, citez les commandes réellement exécutées et
  leur résultat, ainsi que les limites constatées.

## Ajouter un connecteur

1. Ajouter la variante dans `ConnectorId` et `ConnectorId::ALL`
   (`crates/glm-connect/src/lib.rs`), avec libellé, catégorie, capacités et
   approbations requises.
2. Implémenter les sondes/lectures/envois dans le crate `glm-connect`
   (identité vérifiée avant « connecté », erreurs typées `auth`, `network`,
   `rate_limit`, etc.) sans jamais journaliser de secret.
3. Exposer les commandes Tauri dans `apps/desktop/src-tauri/src/connections.rs`
   et `commands_connections.rs`, puis la carte/UI dans
   `apps/desktop/src/components/ConnectionsView.tsx` avec traductions fr/en
   (`connections.<id>.*`).
4. Ajouter les tests Rust (mocks HTTP locaux, états, reprise, approbations) et
   Vitest/E2E (`e2e/connection.spec.ts`, cycle de vie connecté → erreur →
   réessayer → déconnecté, journal visible). Mettre à jour
   `docs/PROVIDERS.md`.

## Ajouter un adaptateur d'agent

1. Ajouter le `AgentSpec` dans `crates/glm-agents/src/adapter.rs` (binaire,
   détection, commande headless, format de sortie, routage éventuel par
   variables d'environnement ou fichier de config isolé) et ses tests
   (`builtins()`).
2. Si l'agent est routable vers le serveur local, ajouter le mode d'injection
   (env/config temporaire sans secret en argv) et un test avec serveur mock
   observable.
3. Documenter l'agent dans `docs/ADAPTERS.md` (commande, source des flags,
   statut de validation réelle ou limite explicite « non testé »).

## Ajouter un bot

1. Ajouter le preset dans `glm_core::PRESET_BOTS`
   (`crates/glm-core/src/lib.rs`) : identifiant stable, nom, persona, seed
   d'avatar, permissions/outils par défaut.
2. Vérifier l'insertion idempotente via `seed_presets` dans `glm-memory` (ne
   jamais écraser un bot existant) et les tests de restauration des presets.
3. Ajouter le cas Vitest/UI si nécessaire (Botothèque, sélection, avatar Dot,
   mémoire dédiée) et la traduction fr/en des nouveaux libellés.

## Process de release

1. Développer sur une branche, mettre à jour `docs/CHANGELOG.md` (Ajouté /
   Modifié / Corrigé / Vérifié / Limites) et la documentation.
2. Mettre à jour la version (SemVer) partout (voir Conventions ci-dessus) et
   régénérer `Cargo.lock` si nécessaire.
3. Lancer `pnpm check` et les audits :
   `cargo audit`, `cargo deny check`, `pnpm audit --prod`.
4. Construire les artefacts : `makepkg -f --nodeps` (paquet Arch local) et
   `pnpm tauri build --bundles appimage` (AppImage), puis `SHA256SUMS` et les
   signatures `.asc` (GPG) et `.minisig` (updater Minisign) via
   `scripts/sign-release.sh` et `scripts/sign-updater.sh`.
5. Commiter proprement, créer un **tag signé** `vX.Y.Z` (`git tag -s`),
   pousser `main` et le tag (jamais de push forcé).
6. Publier la release GitHub avec le paquet Arch, l'AppImage, `SHA256SUMS`,
   `SHA256SUMS.asc`, les `.asc` et `.minisig` (7 assets). Ne pas publier sur
   un dépôt tiers sans accord explicite.
7. Installer via `pkexec pacman -U` (jamais `makepkg` en root), vérifier
   l'application installée (`glm --version`, lancement, données) et consigner
   les preuves dans le CHANGELOG. Nettoyer les fichiers temporaires.

## Pull requests

1. Forkez le dépôt et créez une branche depuis `main`.
2. Implémentez le changement avec ses tests (Vitest, Rust et/ou Playwright).
3. Mettez à jour la documentation concernée (`README.md`, `docs/`).
4. Vérifiez `pnpm check` et décrivez dans la PR les preuves obtenues.
5. Les commits doivent suivre les Conventional Commits et être signés si vous
   disposez d'une clé GPG (`git commit -S`).

## Signalements de sécurité

Ne publiez pas de vulnérabilité dans une issue publique : suivez
[SECURITY.md](SECURITY.md).

# Contribuer à GLM Desktop

Merci de votre intérêt ! Les contributions sont bienvenues sous forme de
rapports de bug, de suggestions ou de pull requests ciblées.

## Avant de commencer

- Ouvrez une issue pour discuter d'un changement important (architecture,
  dépendance lourde, changement d'interface) avant d'écrire du code.
- Un correctif = un sujet. Évitez les refactorisations hors périmètre.
- Ne joignez **aucun secret** (clé API, jeton, fichier `.env`, base SQLite
  personnelle, capture du trousseau).

## Environnement

Prérequis détaillés dans le [README](README.md#prérequis). En résumé :
Rust (toolchain du dépôt), Node.js ≥ 22, pnpm 12, GTK 3, WebKitGTK 4.1,
libsoup 3 et les outils optionnels d'OCR/voix.

```bash
pnpm install --frozen-lockfile
pnpm check
```

`pnpm check` enchaîne le typecheck TypeScript, les tests Vitest, `cargo fmt`,
`cargo clippy -D warnings`, les tests Rust du workspace et les tests E2E
Playwright. Un changement n'est acceptable que si cette commande est verte.

## Conventions

- **Langue** : interface et documentation en français et en anglais ; toute
  nouvelle chaîne UI doit exister dans les deux dictionnaires de
  `apps/desktop/src/i18n/index.ts`.
- **Design** : respecter les tokens Graphite Aurora et la mise en page testée
  de 1024 à 1920 px.
- **Secrets** : uniquement dans le trousseau système (Secret Service), jamais
  dans SQLite, les logs ou un fichier de configuration.
- **Migrations SQLite** : une migration par version, idempotente, testée sur
  une copie de la base réelle avec sauvegarde/restauration préalable.
- **Honnêteté** : pas de stub silencieux ; une limite non résolue est
  documentée dans `README.md` et `docs/CHANGELOG.md`.
- **Preuves** : dans le CHANGELOG, citez les commandes réellement exécutées et
  leur résultat, ainsi que les limites constatées.

## Pull requests

1. Forkez le dépôt et créez une branche depuis `main`.
2. Implémentez le changement avec ses tests (Vitest, Rust et/ou Playwright).
3. Mettez à jour la documentation concernée (`README.md`, `docs/`).
4. Vérifiez `pnpm check` et décrivez dans la PR les preuves obtenues.
5. Les commits doivent être lisibles et signés si vous disposez d'une clé GPG
   (`git commit -S`).

## Signalements de sécurité

Ne publiez pas de vulnérabilité dans une issue publique : suivez
[SECURITY.md](SECURITY.md).

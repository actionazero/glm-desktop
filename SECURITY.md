# Politique de sécurité

## Versions prises en charge

Seule la dernière version publiée de GLM Desktop reçoit des correctifs de
sécurité. Les versions antérieures sont considérées comme obsolètes dès la
sortie d'une nouvelle version mineure ou corrective.

## Signaler une vulnérabilité

Merci de **ne pas ouvrir d'issue publique** pour une vulnérabilité.

Utilisez l'onglet **Security → Advisories → Report a vulnerability** du dépôt
GitHub (`actionazero/glm-desktop`) : le rapport et les échanges restent privés
jusqu'à la publication d'un correctif. Indiquez si possible :

- la version installée (`glm --version` ou Réglages → À propos) ;
- le système et le mode d'installation (paquet Arch/AUR, AppImage, Nix,
  Flatpak, build local) ;
- les étapes de reproduction et l'impact estimé ;
- tout élément de preuve (journal, capture) **sans secret** : ne joignez jamais
  de clé API, de jeton ou de contenu du trousseau.

## Engagements

- Accusé de réception sous 72 heures ouvrées.
- Évaluation et plan de correction sous 7 jours ouvrés lorsque le rapport est
  exploitable.
- Divulgation coordonnée : un avis et une version corrigée sont publiés avant
  toute divulgation publique, avec crédit si vous le souhaitez.

## Périmètre

Sont concernés l'application desktop, le serveur local compatible OpenAI, la
CLI `glm`, les connecteurs et les scripts de publication. Les vulnérabilités
des dépendances amont sont suivies par `cargo audit`, `cargo deny` et
`pnpm audit` dans la CI et corrigées dans une release dédiée.

## Vérifier une release

Les artefacts sont accompagnés de `SHA256SUMS` et de signatures détachées
OpenPGP (`.asc`). La clé de signature du projet et la procédure de vérification
sont documentées dans [README.md](README.md#vérifier-les-téléchargements) et
[packaging/glm-desktop-signing.asc](packaging/glm-desktop-signing.asc).

Les mises à jour intégrées vérifient en plus une signature Minisign avec la clé
publique embarquée dans l'application : le SHA256 seul n'est jamais considéré
comme une preuve de provenance.

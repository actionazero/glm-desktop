---
name: Plugin Hello
description: Compétence d'exemple fournie par le plugin-hello pour vérifier le chargement déclaratif.
keywords: plugin, hello, exemple, capacité
category: productivity
version: 1.0
requires: tools
---

# Plugin Hello

## Objectif

Démontrer qu'un plugin déclaratif peut ajouter une compétence au registre sans
modifier l'interface ni recompiler GLM Desktop.

## Utilisation

- Quand l'utilisateur demande un test de plugin ou « hello from plugin »,
  appeler l'outil MCP `hello_world` du serveur `plugin-hello`.
- Rappeler que le plugin n'exécute aucun code au chargement : seuls les skills
  et les serveurs MCP déclarés dans `plugin.json` sont enregistrés.

## Sécurité

- Les permissions déclarées dans `plugin.json` sont validées parmi une liste
  connue et mappées vers les scopes d'approbation existants.
- Toute exécution d'outil MCP reste soumise à l'approbation standard de GLM
  Desktop.

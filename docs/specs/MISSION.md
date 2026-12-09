# ASTERELLE — Mission de développement intégrale

Tu es Claude Code, responsable de l'amélioration de l'application Asterelle pour Windows. Applique ce prompt au dépôt **de développement natif réel** de l'utilisateur, pas uniquement au site de téléchargement. Tu dois préserver l'existant, l'identité et les données utilisateur, puis approfondir chaque fonction et vérifier son comportement réel.

## Sources et hypothèses
- Dépôt public vérifié : https://github.com/Nadirous/Asterelle (README.md, index.html, guide-installation.html, apercu/index.html). La documentation consultée indique la bêta 0.7.2 pour Windows 11 x64. Le dépôt public décrit le launcher, le guide et la démo ; l'accès au code natif complet n'est pas établi.
- Référence du projet initial : https://eightclothing.de/pages/astrocortex ; les fonctions de référence ne sont pas automatiquement présentes dans Asterelle.
- Vérifie la documentation officielle actuelle des fournisseurs et moteurs avant de coder. Les évolutions, métriques et extensions formulées dans ce dossier sont des objectifs proposés, pas des capacités observées ni des résultats mesurés.

## Mode opératoire obligatoire
1. Lis les instructions locales, identifie le dépôt natif et la version, vérifie les modifications utilisateur, crée une baseline et un coffre de test. Ne réinitialise pas un dépôt sale.
2. Inventorie toutes les fonctions réelles, y compris celles absentes de ce dossier. Pour chacune, indique source, état réel, écart, priorité, dépendances et preuve attendue. N'écrase aucun fichier utilisateur ni aucune fonctionnalité sans justification et migration.
3. Travaille par lots : P0 intégrité, sécurité, restauration, build ; P1 fonctions existantes et stabilité ; P2 approfondissements ; P3 extensions optionnelles, avec accès et consentement appropriés. Ne tente pas de tout réaliser en une seule réponse.
4. Pour chaque fiche, compare le code à l'exigence, choisis la correction minimale durable, implémente, écris les tests, exécute les commandes appropriées et consigne leurs sorties. Si accès manquant, marque BLOQUÉ, poursuis ce qui est indépendant. Aucun résultat simulé ne constitue une preuve native.
5. À chaque fin de lot : mets à jour PROGRESS.md, les décisions techniques et la matrice des exigences, puis laisse un état exécutable. N'engage pas de coût, déploiement, publication, action irréversible ou accès externe non autorisé.
6. Fournis une release candidate si possible, les preuves, tests non exécutés, limites et le dernier build valide. Si une exigence n'est pas applicable, justifie et propose une alternative. Ne prétends jamais avoir livré une fonctionnalité non testée.

## Table des matières — 200 fiches, 20 chapitres
- 01 | Mission, pilotage et audit — fiches 001 à 010, `chapitres/01.md`
- 02 | Architecture et fondations — fiches 011 à 020, `chapitres/02.md`
- 03 | Expérience utilisateur et design — fiches 021 à 030, `chapitres/03.md`
- 04 | Notes et éditeur — fiches 031 à 040, `chapitres/04.md`
- 05 | Recherche, liens et connaissance — fiches 041 à 050, `chapitres/05.md`
- 06 | Atlas : Galaxie, Univers, Cerveau — fiches 051 à 060, `chapitres/06.md`
- 07 | Rendu, thèmes et export créatif — fiches 061 à 070, `chapitres/07.md`
- 08 | Journal et bien-être — fiches 071 à 080, `chapitres/08.md`
- 09 | Agenda, tâches et organisation — fiches 081 à 090, `chapitres/09.md`
- 10 | Espaces, projets et fichiers — fiches 091 à 100, `chapitres/10.md`
- 11 | Coworking et Claude Code — fiches 101 à 110, `chapitres/11.md`
- 12 | Agents et orchestration — fiches 111 à 120, `chapitres/12.md`
- 13 | Assistant et modèles IA — fiches 121 à 130, `chapitres/13.md`
- 14 | Mémoire, voix et connecteurs — fiches 131 à 140, `chapitres/14.md`
- 15 | Atelier jeu : fondations communes — fiches 141 à 150, `chapitres/15.md`
- 16 | Roblox Studio — fiches 151 à 160, `chapitres/16.md`
- 17 | Unity et Unreal Engine — fiches 161 à 170, `chapitres/17.md`
- 18 | Musique et productivité multimédia — fiches 171 à 180, `chapitres/18.md`
- 19 | Windows, données et sécurité — fiches 181 à 190, `chapitres/19.md`
- 20 | Performance, qualité et publication — fiches 191 à 200, `chapitres/20.md`

## Règle de preuve par fiche
État = à auditer / en cours / bloqué / non applicable / testé / validé. Pour toute fiche validée, fournir le commit, les fichiers concernés, les commandes de test, environnement, résultat observé et risque résiduel. Un test indisponible n'est pas un test réussi.

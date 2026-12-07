# Coworking · Asterelle

## Diriger Claude Code depuis l’application

Dans l’application de bureau, **Claude Code** ouvre le Coworking depuis n’importe quel espace. Dans **Préparer une mission**, choisis l’espace et le projet concernés, puis décris l’objectif. Avec **Préparer dans Claude Code**, utilise le dossier proposé ou choisis un autre dossier local. Tu peux aussi écrire directement dans le panneau **Piloter Claude Code**.

Le mode **Éco** sélectionne Haiku, avec 8 étapes au maximum et un budget estimé par session de 0,25 USD par défaut. Le mode **Équilibré** sélectionne Sonnet et permet jusqu’à 16 étapes. Règle le budget avant de démarrer la session et active les sous-agents quand ton travail se prête à la répartition. Le panneau affiche le coût estimé renvoyé par Claude Code. Le budget, les quotas et la facturation s’appliquent à ton compte Claude.

Les réponses apparaissent dans le panneau et les personnages suivent les événements de la session sur le plan. Les demandes d’autorisation affichent l’action proposée. Tu peux l’autoriser une fois ou la refuser.

Ouvre **Configurer Claude Code**, installe le client depuis Asterelle s’il manque et connecte ton propre compte dans le navigateur. **Interrompre** arrête le tour en cours pour reprendre la conversation avec une autre consigne. Le fil reste disponible pendant la session, y compris si tu reviens au coworking depuis un autre espace. **Fermer la session** vide le panneau. Le parcours de test vérifie l’envoi, le refus et l’accord d’une écriture sur disque, l’affichage de deux sous-agents, la suite du fil et l’interruption avec le client officiel et une API locale simulée. [Parcours Electron](../scripts/claude-desk-ui.mjs)

L’espace affiche les événements de la session Claude Code sur un plan avec bureaux partagés, salle de réunion et coin pause. Les sous-agents ont des personnages distincts. L’activité d’un personnage s’affiche en cliquant sur lui ou sur sa ligne dans l’équipe.

Le choix du projet, de l’espace et du modèle de mission appartient au Coworking. Le constructeur reçoit le panneau chargé de préparer la consigne et de suivre la session. Une autre intégration peut fournir son propre panneau et ses contrôles natifs en réutilisant la préparation des missions. [Coworking](../src/coworking.mjs) · [Panneau Claude Code](../src/claude-panel.mjs)

## Relier une session

1. Ouvrez **Coworking → En direct → Suivre un terminal existant → Relier Claude Code**.
2. Copiez la commande affichée. Dans PowerShell, depuis le dossier de votre projet, lancez cette commande avec Claude Code installé et connecté. Elle charge le module Asterelle pour cette session.
3. Demandez à Claude Code de déléguer des tâches à plusieurs sous-agents. Par exemple, demandez à l’un de repérer les fichiers concernés par un changement, à un second de proposer les tests utiles et à un troisième de vérifier la documentation.
4. Laissez la fenêtre Asterelle ouverte. Pendant que Claude Code traite la demande, le plan montre les agents, les outils signalés, les autorisations en attente et les fins de travail. Le terminal Claude Code reste l’endroit où vous donnez les instructions et approuvez les actions.

Pour relier une session existante, relancez-la avec le module chargé. La référence CLI décrit les options `--continue` et `--resume`. L’application ne récupère pas l’historique de sessions qui précèdent la liaison. [Référence CLI](https://code.claude.com/docs/en/cli-reference)

Sélectionnez **Démonstration** pour découvrir le plan sans Claude Code. Les événements de ce mode sont simulés et clairement indiqués.

## Données affichées

Le module utilise des événements officiels Claude Code, dont `SessionStart`, `SubagentStart`, `SubagentStop`, `PreToolUse`, `PostToolUse` et `PermissionRequest`. Il observe l’exécution et n’accorde aucune autorisation. Les états et déplacements représentent les événements reçus. Ils ne mesurent ni la progression d’une tâche, ni le temps de raisonnement. Des outils sont attribués aux sous-agents lorsque Claude Code fournit leur identifiant. [Référence des événements Claude Code](https://code.claude.com/docs/en/hooks)

Asterelle reçoit les événements au moyen d’un serveur borné à `127.0.0.1`, avec un jeton propre à la liaison. Le module et sa configuration sont écrits dans le profil Asterelle. La vue utilise les identifiants de session et d’agent, les noms de type d’agent, le nom du dossier de projet, les catégories d’outils et les états. Une empreinte du dossier de projet sert à retrouver ses noms de bureaux dans le profil. Les contenus des messages et fichiers, les chemins complets, les commandes d’outils et les résultats sont écartés. Le journal d’activité est temporaire. **Arrêter l’écoute** coupe la liaison sans fermer Claude Code. Une nouvelle écoute peut reprendre une session qui continue à émettre des événements.

L’utilisation habituelle de Claude Code conserve les conditions de connexion et de facturation de votre compte. Cette version vise les sous-agents signalés par les événements Claude Code. Les sessions distantes et l’association automatique de collègues issus de l’expérimentation Agent Teams restent hors périmètre.

## Vérifications

- Tests Node de l’attribution des outils, de la séparation des sessions et du filtrage des données.
- Parcours Electron sous Linux, avec événements injectés localement. Vérifie le plan et ses personnages, la sélection, la connexion, la commande copiée, le rejet des requêtes non autorisées, les sessions, les salles et la reprise de l’écoute. [Résultats](essais-ui-coworking.log)
- Client officiel Claude Code 2.1.337 sous Linux, branché sur une API de test locale. Le client a lancé deux sous-agents via l’outil Agent de Claude Code, lu un fichier de test pour chacun et remonté les événements de terminaison. Le modèle a reçu des réponses simulées. [Résultats](essais-claude-coworking.log)
- Le fonctionnement sous Windows 11 avec un compte Claude réel reste à vérifier sur la machine cible.

[Capture du coworking en mode démonstration](captures/10-coworking.png)

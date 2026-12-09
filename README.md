# Asterelle

Asterelle est un atelier de notes et de projets en français pour Windows 11 x64. Il ouvre un dossier de fichiers Markdown, représente ses dossiers et liens dans un atlas 3D et propose un journal guidé, un agenda local et un assistant facultatif. Le coffre de démonstration contient 48 notes fictives. L’interface, la marque et les graphismes 3D ont été conçus pour Asterelle.

## Installer et ouvrir un coffre

1. Extrayez le ZIP d’installation, puis lancez `Asterelle-Setup-<version>-x64.exe`. L’installation se fait pour le compte Windows courant, dans `%LOCALAPPDATA%\Programs\Asterelle`. Lancez ensuite **Asterelle** depuis le menu Démarrer.
2. Pour utiliser le ZIP portable, extrayez **tout** son contenu dans un dossier, puis lancez `Asterelle.exe`. Cette distribution utilise aussi le profil Asterelle du compte courant.
3. Explorez la démo, puis choisissez **Coffre → Ouvrir un dossier Markdown**. Un dossier vide convient. Avec un coffre Obsidian, fermez les brouillons en cours avant de changer de coffre.

Les binaires sont non signés. Windows peut afficher un avertissement SmartScreen. Les fichiers d’origine sont en UTF‑8. Pour créer et déplacer des notes, utilisez un volume local compatible avec les liens physiques, par exemple NTFS.

[Guide d’installation et de dépannage](docs/windows-launcher/guide-installation.html)

## Construire depuis les sources

L’application de bureau utilise Node 24, Electron et un moteur de recherche Rust compilé en WebAssembly. Avec Cargo et la cible Rust installés, `npm run build` construit l’interface et le moteur. `npm run build:web` construit l’aperçu navigateur avec la recherche JavaScript.

```bash
rustup target add wasm32-unknown-unknown
npm ci
npm run build
```

[Architecture et comparaison des outils](docs/chantier-rust-produit.md)

## Commencer un projet

La mise à jour 0.7.0 affiche un guide en cinq étapes au premier démarrage. Tu peux le passer et le retrouver avec **Premiers pas → Revoir le guide pas à pas**.

Depuis **Mon atelier**, choisissez **Nouveau projet** puis une carte de modèle (jeu, révisions, dessin, business, organisation ou libre). Asterelle crée un dossier et une fiche Markdown dans votre coffre. L’accueil réunit vos projets, les échéances et rendez-vous du jour et vos notes récentes. La navigation latérale donne accès aux espaces. Le bouton **Espaces** permet de choisir les outils épinglés et la recherche retrouve aussi les espaces masqués.

Le bouton **Afficher le coffre** dans la barre d’outils ouvre les dossiers Markdown. Dans **Notes**, le panneau de connexions regroupe les liens de la note active. La navigation passe en bas de l’écran en fenêtre mobile.

| Raccourci | Action |
|---|---|
| Ctrl+K | Rechercher dans les notes, les rendez-vous locaux et les commandes |
| Ctrl+Alt+N | Capturer une idée vers `Boîte de réception` (modifiable dans Réglages) |
| Espace, avec la carte active | Transformer l’univers en cerveau et revenir |
| G, hors saisie | Rejouer l’apparition des notes par date |
| F11 | Plein écran |
| Glisser, Maj+glisser, molette | Pivoter, déplacer et zoomer la carte |

## Notes et fichiers

- **Notes** propose un éditeur texte Markdown et un aperçu. L’enregistrement se déclenche pendant la saisie. Dans le panneau Connexions, cliquez sur un lien entrant ou sortant pour ouvrir sa note. Une mention en texte peut être transformée sur demande.
- **Gérer** déplace ou renomme une note vers un chemin libre et conserve une copie. La mise à la corbeille demande confirmation et crée aussi une copie. Les chemins inscrits dans les autres notes conservent leur texte. Après un déplacement, corrigez les références explicites si nécessaire.
- Les changements externes sont relus environ toutes les deux secondes pendant que la fenêtre est visible, puis au retour au premier plan. Si le texte a changé au moment d’une sauvegarde, le brouillon est conservé dans le profil et une copie Markdown est écrite si la tentative atteint le coffre. Utilisez **Enregistrer sous une autre note** ou choisissez la version du disque après consultation.
- L’index est reconstruit en mémoire. Les liens wiki courants, les alias et les liens Markdown relatifs sont pris en charge. La résolution préfère une cible portant le même nom dans le dossier courant, puis exige une cible unique. Les références ambiguës restent non résolues. Les extensions Obsidian et la navigation vers les blocs ou titres précis sont hors périmètre.

## Journal, agenda et vidéo

- Le journal enregistre ses champs dans un bloc identifié de la note quotidienne. Les autres sections de cette note sont conservées. Asterelle lit `.obsidian/daily-notes.json` pour le répertoire et les motifs de date usuels. Les modèles quotidiens Obsidian et les jetons Moment exotiques ne sont pas exécutés.
- L’agenda permet de noter des rendez-vous à la journée et d’afficher les tâches Markdown `- [ ] Exemple`. Ajoutez une échéance `@AAAA-MM-JJ` ou `📅 AAAA-MM-JJ` à une tâche pour signaler le jour sur le calendrier. Le filtre Dossier sert aux projets.
- La chronologie se base sur la date de création du fichier lue par Node, avec repli sur la date de modification si la création est indisponible. Une copie de coffre peut modifier ces métadonnées. Les notes livrées en démo ont des dates fixes.
- **Exporter** produit du WebM VP8 à 60 images/s avec une scène univers, cerveau, transformation ou chronologie. Dimensions 1280 × 720, 720 × 720 ou 720 × 1280. Le moteur trace chaque image avec une position de caméra et un timestamp calculés. Le rendu peut prendre plusieurs minutes selon le GPU. Choisissez la source **Démonstration** pour obtenir une vidéo dépourvue de vos notes.

## Configurer l’assistant

1. Ouvrez **Assistant**, sélectionnez un fournisseur et renseignez l’identifiant du modèle. Pour Ollama, démarrez votre serveur local sur `127.0.0.1:11434` et téléchargez le modèle via Ollama. Asterelle n’a besoin d’aucune clé pour ce fournisseur.
2. Pour **OpenAI**, **Anthropic** ou **Google Gemini**, ajoutez une clé API dans **Réglages**. Sous Windows, Electron coffre les clés avec la protection du compte système. Le bouton **Tester** interroge la liste des modèles. Les abonnements aux produits de chat et les API ont leurs propres conditions. La consommation des API peut être facturée par le fournisseur.
3. Choisissez les notes, faits et messages antérieurs à transmettre dans **Contexte à envoyer**. Les pièces jointes prises en charge sont les fichiers de texte jusqu’à 120 Ko. Cliquez sur **Envoyer à…** pour lancer le flux. **Annuler la réponse** interrompt la requête.
4. Pour la voix, installez la reconnaissance vocale et une voix françaises dans les paramètres de langue de Windows. Maintenez **Parler** puis relâchez pour transcrire dans le champ Message. Le micro s’arrête au relâchement et la dictée passe par la reconnaissance Windows locale. Le texte dicté reste dans le champ tant que vous ne choisissez pas de l’envoyer. **Lire la dernière réponse** utilise une voix locale disponible.

### Connecteurs

La configuration actuelle utilise des jetons fournis par l’utilisateur. Pour Google, utilisez un jeton OAuth autorisé avec une portée minimale compatible avec le service choisi (`gmail.metadata` ou `gmail.readonly`, `calendar.events.readonly`, `drive.metadata.readonly`). Les jetons Google expirés doivent être remplacés. Pour Notion, configurez le jeton d’une intégration et partagez les pages choisies avec elle. Les lectures s’effectuent au clic sur **Consulter**. Gmail affiche des métadonnées, Calendar des événements, Drive des entrées de fichier et Notion des pages accessibles. Les connecteurs ne proposent aucune action d’écriture.

La configuration et les appels réels de ces services nécessitent des identifiants autorisés de votre côté. Les essais inclus utilisent uniquement des réponses simulées.

## Piloter Claude Code dans le coworking

1. Dans **Coworking → Configurer Claude Code**, installe Claude Code s’il manque, puis clique sur **Connecter mon compte**. Termine la connexion dans ton navigateur. Les missions utilisent les limites de ton compte.
2. Clique sur **Claude Code** depuis un espace ou ouvre **Coworking → Préparer une mission**. Choisis l’espace, le projet et l’objectif, puis prépare la consigne dans Claude Code. Confirme le dossier que Claude utilisera.
3. Envoie une consigne. Le mode Éco utilise Haiku, un budget estimé de 0,25 USD et travaille sans sous-agents par défaut. Les réponses et les demandes d’autorisation arrivent dans le panneau. Le plan du coworking affiche l’activité de la même session.
4. Envoie une nouvelle consigne pour poursuivre le fil. Utilise **Interrompre** avant de réorienter un travail en cours. **Fermer la session** ferme Claude Code pour cet échange et vide la conversation locale du panneau.

Le panneau utilise le client Claude Code du poste et l’authentification configurée pour ce client. Dans **Réglages → Apparence**, tu peux passer de l’atelier clair à l’atelier de nuit. [Guide du coworking](docs/COWORKING.md) · [Installation officielle de Claude Code](https://code.claude.com/docs/en/setup)

### Suivre une session ouverte dans un terminal

1. Installez Claude Code selon les instructions d’Anthropic et connectez-le normalement dans votre terminal.
2. Dans Asterelle, ouvrez **Coworking → En direct → Suivre un terminal existant → Relier Claude Code**, puis **Copier la commande**.
3. Dans PowerShell, placez-vous dans votre projet et collez la commande. Demandez à Claude Code de répartir une tâche entre plusieurs sous-agents. Laissez Asterelle ouvert pendant le travail. Les décisions et autorisations restent dans le terminal Claude Code.

Cliquez sur un personnage pour suivre son activité. Les agents travaillent aux bureaux, passent en salle de réunion lors d’une délégation et rejoignent le coin pause en fin de travail. Sélectionnez une session ou une salle si plusieurs équipes sont présentes. Le mode **Démonstration** est disponible sans compte et présente une activité simulée.

**Préparer une mission** compose une consigne à partir de votre objectif et d’un modèle d’équipe. Copiez-la dans le terminal Claude Code pour démarrer le travail. Dès qu’une session est détectée, vous pouvez filtrer l’activité pour retrouver les outils, les demandes d’autorisation ou les événements de la session.

Le module d’observation communique avec Asterelle en boucle locale. Il n’enregistre pas les prompts, les commandes, les arguments des outils ni leurs résultats. [Guide détaillé et vérifications](docs/COWORKING.md) · [Installation officielle de Claude Code](https://code.claude.com/docs/en/setup)

## Sauvegarder et restaurer

1. Fermez Asterelle et copiez le dossier complet de chaque coffre. Sauvegardez aussi `%APPDATA%\asterelle`, le profil qui contient le coffre démo, les réglages, les brouillons, les récupérations, l’agenda et la conversation.
2. Pour restaurer un coffre, recopiez son dossier puis choisissez-le dans Asterelle. Pour restaurer le profil sur le même compte, fermez l’application avant de replacer sa copie. Gardez les chemins d’origine si vous souhaitez retrouver les rendez-vous et brouillons rattachés à des coffres précis. Ressaisissez les clés si la protection système ne peut plus les déchiffrer.
3. **Réglages → Exporter les données locales** sauvegarde les notes, brouillons, rendez-vous, faits et conversations dans un JSON consultable. La conversation peut aussi être exportée en Markdown. La restauration du profil s’effectue par copie. Les exports ne contiennent aucune clé API.

## Compiler et tester

Installez Node.js 24 x64 avec npm. Depuis les sources sous Windows, exécutez `./scripts/Package-Windows.ps1`. Les fichiers sont générés dans `release\`. Passez `-PortableOnly` pour demander uniquement le ZIP. Les téléchargements de dépendances, du moteur Electron et des outils d’emballage sont nécessaires à la première compilation.

```text
npm ci
npm test
npm run build
npm run package:win
```

Variantes de vérification dans l’environnement Linux de développement, avec Chromium et Electron installés.

```text
npm run test:ui
npm run test:ui -- --native-only
npm run test:ui -- --video-only
```

`CHROMIUM_BIN`, `ELECTRON_BIN` et `ASTERELLE_TEST_OUTPUT` permettent de changer les chemins utilisés par les tests. Les commandes de test Chromium et Electron de ce projet sont prévues pour Linux headless. Pour la compilation croisée, préparez un dossier avec l’archive Windows x64 officielle d’Electron et passez-le comme `electronDist` à `electron-builder --win dir --x64`. Le script `npm run package:nsis-local` compile ensuite le programme d’installation à partir de `release/win-unpacked` avec NSIS. Définissez `MAKENSIS` et `NSISDIR` si votre distribution NSIS le demande.

Consultez [les vérifications de la version initiale](docs/VALIDATION.md), [l’étude des références](docs/REFERENCES.md) et les [licences](licenses).

## Projets Roblox et personnalisation

Crée un projet **Jeu Roblox** puis ouvre **Atelier Roblox Studio**. Enregistre le plugin et suis le guide intégré pour l’installer dans Roblox Studio. Relie une place de test, vérifie le Luau puis applique la version depuis le plugin. Les modules versionnés sont déposés dans **ServerStorage → Asterelle_Test**. Le contrôle de la carte relève des informations sur les départs, les objets, les textes et le rendu de la vue dans Studio. Le suivi indique les essais effectués et les vérifications encore nécessaires dans Roblox Studio. [Suivi de la bêta](docs/BETA.md) · [Plugins Roblox Studio](https://create.roblox.com/docs/studio/plugins)

Pour vérifier des objets, ouvre **Scénarios de test** et indique pour chacun son chemin sous Workspace et le résultat attendu. Dans l’application de bureau, choisis la place reliée puis clique sur **Envoyer à Studio**. Dans le plugin à jour, clique sur **Lancer ce scénario**. Asterelle conserve le dernier résultat par place et les messages de la console reçus pendant la vérification. Tu peux y joindre une capture PNG et exporter le rapport en JSON. La capture est enregistrée dans **Captures Roblox**, à l’intérieur du dossier du projet.

Dans un projet **Jeu**, le bouton **Ouvrir dans un moteur de jeu** prépare un projet Unity 6 LTS ou Unreal Engine 5.6. Choisis les niveaux 2D ou le décor 3D, puis télécharge le ZIP ou sélectionne ton éditeur. Chaque projet contient les instructions d’ouverture et les données Asterelle. Unreal demande les outils de compilation C++ pour ouvrir le projet.

**Ouvrir la scène 3D** permet de dessiner des volumes, importer un GLB ou un glTF aux textures incorporées, comparer les angles et exporter la sélection en GLB. Dans l’application de bureau, **Ressources du jeu** affiche aussi un modèle tournant et propose d’ouvrir les fichiers GLB, glTF et BLEND du projet dans Blender si celui-ci est installé.

Le **Suivi des joueurs** associe des chiffres saisis aux retours de la même étape et de la même version. Dans **Sortie du jeu → Mises à jour**, **Préparer l’annonce** compose un texte révisable. L’application de bureau permet de vérifier le webhook du salon Discord choisi et de confirmer la publication.

Le projet permet aussi de trouver les ressources locales et celles du Creator Store, de documenter leurs droits, de préparer un guide pour les joueurs et de suivre les retours par niveau et version.

Dans **Réglages → Personnaliser Asterelle**, choisis l’apparence, la taille et la couleur de chaque espace, l’ordre du menu et les réglages de lecture. Enregistre un profil pour retrouver la même configuration d’une séance à l’autre ou l’exporter vers un autre ordinateur.

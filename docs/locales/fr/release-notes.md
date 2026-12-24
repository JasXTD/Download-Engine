## 3.23.1 — 2026-12-24

### Reprise des téléchargements

Si une adresse temporaire expire, Download Engine peut rouvrir le lien d’origine et comparer les données enregistrées à celles du serveur avant de reprendre à la nouvelle adresse. Firefox vérifie que l’application de bureau est prête avant de suspendre un téléchargement.

### Sécurité des fichiers

La fenêtre vidéo indique le site source. Les fichiers détectés comme vidéos par le navigateur reçoivent une extension audio ou vidéo. Sous Windows, « Ouvrir avec… » respecte le réglage d’analyse avant ouverture. Les clients MCP peuvent enregistrer des fichiers uniquement dans le dossier de téléchargement, les dossiers de catégories configurés et leurs sous-dossiers.

### File d’attente et torrents

L’application démarre même si une entrée de téléchargement est illisible. Le planificateur verrouille moins souvent la base de données au repos. Si vous sélectionnez un fichier supplémentaire juste avant la fin d’un torrent, l’application le vérifie avant de marquer le torrent comme terminé.

## 3.23.0 — 2026-12-12

### Téléchargement de vidéos

Choisissez la qualité, le son et le dossier dans une seule fenêtre. L’application mémorise la résolution choisie lors de la mise en file et accepte les listes HLS de 8 Mio chacune. Pour les Shorts YouTube, le bouton apparaît après deux secondes. L’application réessaie les redirections vers le même Short et peut utiliser un second lecteur pour certaines vidéos publiques destinées aux enfants.

### TikTok dans le navigateur

Si la publication ne se charge pas, l’extension peut retrouver le MP4 du clip sélectionné. La session du navigateur est présélectionnée pour ces fichiers. Les cookies restent dans le navigateur. Gardez l’onglet ouvert jusqu’à la fin. Pour modifier ce choix, ouvrez Préférences → Navigateur et IA.

### Navigateur et files d’attente

La configuration détecte les extensions installées et demande confirmation avant de changer de copie de l’application. Les vidéos en pause ou en attente restent connectées à l’onglet ouvert. La récupération des liens vérifie plus strictement les redirections et les adresses du réseau local.

## 3.22.1 — 2026-12-04

### Bloquer des pairs BitTorrent

Dans Préférences → Torrents, vous pouvez bloquer des pairs par adresse IP, réseau, plage d’adresses ou pays. Importez une liste d’adresses IP à bloquer ou une table associant les adresses aux pays depuis un fichier CSV local. Dès que vous enregistrez les règles, l’application coupe les connexions correspondantes, en téléchargement comme en partage.

### Reprendre un téléchargement

Après une pause ou un arrêt inopiné, l’application vérifie les données HTTP enregistrées avant d’en ajouter de nouvelles. Elle vérifie aussi les segments HLS et DASH et les morceaux de torrent enregistrés.

### Télécharger et convertir une vidéo

Pour les publications concernées, le bouton du navigateur réessaie le lien de la publication si le sélecteur propose un fichier générique video.mp4. Une fois un fichier audio ou vidéo téléchargé, ouvrez le convertisseur depuis la fenêtre de fin de téléchargement pour l’enregistrer au format MP3 ou WAV.

[English details](../../../CHANGELOG.md#3221--2026-12-04)

## 3.22.0 — 2026-11-26

### Convertir des fichiers locaux en MP3 ou en WAV

- Ouvrez le convertisseur dans le menu Outils et sélectionnez un ou plusieurs fichiers audio ou vidéo. Le convertisseur extrait la première piste audio de chaque fichier et fonctionne hors ligne.
- Pour le MP3, choisissez 128, 192, 256 ou 320 kbit/s. Le débit par défaut est de 192 kbit/s. Le WAV utilise le format PCM 16 bits sans compression. Si vous annulez le traitement par lot, les fichiers déjà convertis sont conservés.

### Téléchargements et intégration au navigateur

- Les transferts FTP, HLS et DASH évitent les tentatives répétées après épuisement du quota de données. L’extension de navigateur peut récupérer une sélection de liens en attente. Cette version améliore aussi la gestion des fichiers et corrige le décodeur Vorbis du FFmpeg fourni.

[English details](../../../CHANGELOG.md#3220--2026-11-26)

## 3.21.0 — 2026-11-20

### Vérifier les fichiers enregistrés

- Vérifiez plusieurs téléchargements terminés d’une file à l’aide d’un fichier de sommes SHA-256. Pour un torrent terminé, vous pouvez vérifier hors ligne les fichiers sélectionnés à partir des métadonnées conservées.

### Reprendre un téléchargement après avoir libéré de l’espace

- Un téléchargement qui attend de l’espace disque libère sa place dans la file. Une fois l’espace disponible, un téléchargement HTTP reçu en une seule réponse et entièrement en cache peut être enregistré même si le quota de transfert est atteint.

### Mises à jour de l’application

- Le bouton de la page de version ouvre le navigateur par défaut et signale les échecs d’ouverture. Les versions Windows peuvent désormais être distribuées au format MSIX.

[English details](../../../CHANGELOG.md#3210--2026-11-20)

## 3.20.1 — 2026-11-14

### Corrections des téléchargements et de l’interface

- Compatibilité améliorée avec davantage de sites de streaming et de téléchargement. Les requêtes refusées peuvent être réessayées via l’onglet du navigateur validé. Gardez cet onglet ouvert et mettez à jour l’application et l’extension ensemble.

- Correction de la lecture de grands flux, de la reprise, de la fermeture après export d’un rapport de plantage et du déplacement de la liste à l’ouverture d’un dossier. Diagnostics, dépendances de base de données et guide mis à jour.

[English details](../../../CHANGELOG.md#3201--2026-11-14)

## 3.20.0 — 2026-11-10

### Plugins de compte facultatifs

- Trois plugins Lua distincts : All Debrid, Real Debrid et Premiumize.me. Vérifiez les autorisations, activez le plugin, connectez votre compte et générez des liens, puis choisissez les fichiers. Les identifiants sont protégés et les actions peuvent être arrêtées. Les abonnements et limites des services restent applicables.

- Ces trois plugins sont activés par défaut après vérification des autorisations et installation. Vous lancez les actions vous-même ; les choix de désactivation existants sont conservés.

- Les trois plugins de compte en version 1.0.1 acceptent uniquement les liens de téléchargement générés en HTTPS. Si une version de développement est déjà installée, examinez et installez la mise à jour.

[Setup guide (English)](../../debrid-plugins.md) · [English details](../../../CHANGELOG.md#3200--2026-11-10)

## 3.19.1 — 2026-11-10

### Mise à jour du paquet Linux Wayland

- Le paquet Linux active la prise en charge de la fenêtre parente des boîtes de dialogue natives. La sélection de fichiers, l’enregistrement, l’annulation et le remplacement ont été testés. La version reste 3.19.1 : téléchargez-la à nouveau manuellement. Les paquets Windows et macOS restent inchangés.
- Merci de signaler les bugs sur [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues) plutôt que sur Reddit, afin de suivre les signalements et les corrections.

### Détection Dailymotion et aperçu vidéo

- Correction de la détection des vidéos Dailymotion et du bouton de téléchargement. Si un lien échoue, l’application essaie une autre liste de lecture de la même vidéo. Les journaux de diagnostic sont améliorés sans enregistrer de données sensibles.

[English details](../../../CHANGELOG.md#3191--2026-11-10)

## 3.19.0 — 2026-11-08

### BitTorrent v2 et torrents hybrides

- Prise en charge des torrents v2 et hybrides avec vérification SHA-256, sélection des fichiers, reprise et récupération. Le support v1 et les réglages de partage sont conservés.

[English details](../../../CHANGELOG.md#3190--2026-11-08)

## 3.18.1 — 2026-11-08

- L’envoi est désactivé par défaut. Vous pouvez l’activer dans Préférences → Torrents.
- **Autoriser les connexions entrantes ?** D’autres pairs pourront se connecter à cette application. Cela augmente son exposition au réseau. Les réglages du pare-feu et du routeur restent inchangés.
- **Activer UPnP ?** Pendant les transferts torrent, l’application demandera au routeur de rediriger le port TCP du torrent. D’autres pairs pourront alors éventuellement accéder à l’application depuis Internet. Enregistrez les préférences pour appliquer ce changement.

[English details](../../../CHANGELOG.md#3181--2026-11-08)

## 3.18.0 — 2026-11-08

### VPN / interface réseau

- Lier les torrents à une adresse d’interface. Les transferts s’arrêtent si elle disparaît ; les autres téléchargements conservent leurs paramètres.
- DNS utilise aussi cette interface. Utilisez la même version IP que l’adresse sélectionnée. La redirection des ports du routeur est désactivée pendant la liaison.
- TCP / uTP · Chiffré / En clair

[English details](../../../CHANGELOG.md#3180--2026-11-08)

## 3.17.0 — 2026-11-08

### Chiffrement des pairs, uTP et sources web

Ajout du chiffrement MSE/PE des pairs, des connexions uTP et des sources web HTTP/HTTPS. Ces trois options sont désactivées par défaut et peuvent être activées dans les préférences des torrents. Les blocs sont vérifiés et les sources conservées pour reprendre après un redémarrage. La pause, la reprise et l’arrêt de tous les transferts sont plus fiables. Le chiffrement ne masque pas votre adresse IP.

[English details](../../../CHANGELOG.md#3170--2026-11-08)

## 3.16.1 — 2026-11-08

### Corrections des paramètres et commandes

Les paramètres des extensions enregistrent désormais le texte vide et tout le formulaire en une seule transaction. Les modifications non enregistrées sont conservées lors du changement d’extension. Le bouton Enregistrer reste visible dans les petites fenêtres et les mises à jour rechargent les valeurs par défaut. Les menus d’arrêt des torrents partagés et l’affichage des limites de vitesse sont corrigés, et les écritures répétées de progression sont réduites. Le libellé d’export du rapport et les indications de protection et de mise à jour sont corrigés.

[English details](../../../CHANGELOG.md#3161--2026-11-08)

## 3.16.0 — 2026-11-07

### Extensions Lua de démarrage et autorisations

Cinq extensions Lua sont fournies : fichiers publics Internet Archive, originaux Wikimedia Commons, fichiers de versions GitHub, classement des fichiers terminés par type et notifications de fin de file avec démarrage facultatif de la suivante. Choisissez-les dans Extensions → Examples et examinez leurs autorisations avant installation ; leur présence ne les exécute pas. La page vide, la vérification d’installation et les droits par tâche sont plus clairs. L’accès aux fichiers peut être accordé ou retiré après installation. Un guide accompagne la création d’une première extension.

Une modification du paquet invalide la vérification précédente. Les identifiants réservés aux exemples exigent les fichiers fournis à l’identique ; les métadonnées refusent les caractères de contrôle trompeurs. La découverte reste limitée au dossier plugins de l’application. Les traductions des rapports de plantage et de l’interface ont été complétées, la détection des textes à traduire améliorée et le romanche harmonisé. Les anciennes notes manquantes ont été rétablies ; les paquets macOS/Linux incluent les guides et images liés pour une documentation hors ligne complète.

[English details](../../../CHANGELOG.md#3160--2026-11-07)

## 3.15.0 — 2026-11-06

### Noyau des fournisseurs Lua et sous-titres ASS

HTTP dans Lua prend désormais en charge HEAD, PUT, PATCH, DELETE et OPTIONS, des corps binaires limités et des sessions fournies explicitement, liées à une seule origine. Les identifiants restent chiffrés hors du résolveur et ne sont ni enregistrés dans les plans ni transmis aux processeurs hors ligne. Les plans multimédias acceptent des segments de taille inconnue ; lua_stream traite des blocs limités avec des points de contrôle vérifiés pour la pause, la reprise, l’arrêt et la récupération.

Ajout de l’import d’identifiants binaires/RSA protégés par le système, d’octets aléatoires, de SHA-1/SHA-256, de HMAC, de la signature et du déchiffrement RSA ainsi que du déchiffrement de blocs AES. Les sous-titres ASS conservent leurs styles et leurs modifications de formatage intégrées dans MKV ; MP4 les convertit en sous-titres texte. Les nouvelles fonctions d’identifiants et de médias nécessitent une application prenant en charge la version d’écriture des profils 9. Les anciens formats de points de contrôle restent compatibles.

Le laboratoire CENC hors ligne pour les auteurs utilise Lua pour analyser un sous-ensemble limité du chiffrement d’échantillons AVC/AAC, simuler un échange de licence signé, transmettre les clés et assembler les pistes déchiffrées avec des sous-titres ASS. L’authentification des sites, les formats de licence et les analyseurs de conteneurs restent à implémenter en Lua. Les tests utilisent des données générées, sans service ni compte réel ; il ne s’agit pas d’une implémentation complète de CENC.

### Partage et recherche de torrents

Le partage d’un torrent terminé s’arrête désormais de lui-même au ratio 2.0 ou après une semaine, selon ce qui arrive en premier. C’est activé par défaut, y compris pour les profils existants ; les deux limites se modifient ou se désactivent dans Préférences → Torrents. Les envois pendant le téléchargement comptent dans le ratio. La fenêtre d’état affiche le ratio, et un torrent arrêté par une limite garde ses fichiers et propose Partager à nouveau dans son menu.

Les liens magnet sans tracker ne sont plus simplement refusés. La fenêtre Ajouter un téléchargement explique qu’avec une recherche DHT, les autres ordinateurs voient quel torrent vous voulez et votre adresse IP, et ne lance la recherche qu’après un clic sur Chercher dans le DHT. Votre ordinateur n’est annoncé comme pair qu’une fois que la liste de fichiers vérifiée indique un torrent public. Un torrent privé arrête la recherche, et une recherche s’arrête après 10 minutes. Les liens venant des navigateurs, du presse-papiers ou de l’Explorateur ne lancent jamais de recherche d’eux-mêmes.

Nouveau : Configurer mon routeur (UPnP), désactivé par défaut comme les connexions entrantes dont il a besoin. Il ne communique qu’avec la passerelle par défaut du réseau privé, demande une seule règle de redirection valable une heure à la fois et ne supprime que sa propre règle ; macOS l’indique comme indisponible. Les pairs et nœuds DHT découverts sur des ports d’autres services (moins de 1024, ainsi que des ports comme SIP 5060) ne sont jamais contactés. Les téléchargements arrêtés pour une raison liée au DHT affichent désormais cette raison dans la langue choisie.

[English details](../../../CHANGELOG.md#3150--2026-11-06)

## 3.10.2 — 2026-11-04

### Rapports de plantage locaux

L’aide et les journaux permettent de consulter, copier et exporter les rapports de panique Rust et de fermeture anormale. Aucun envoi automatique ; les mots de passe, URL de téléchargement, chemins personnels et images mémoire sont exclus.

[English details](../../../CHANGELOG.md#3102--2026-11-04)

## 3.10.1 — 2026-11-04

### Sécurité et fiabilité

Amélioration des limites de ressources pour la recherche de pairs torrent, de l’annulation et du filtrage des adresses réseau. Mise à jour du stockage des identifiants sur macOS et Linux en préservant les connexions enregistrées. L’enregistrement des dossiers torrent ne remplace plus une destination existante.

[English details](../../../CHANGELOG.md#3101--2026-11-04)

## 3.10.0 — 2026-11-03

### macOS et Linux

Des paquets natifs pour Mac Apple Silicon et Intel et une archive Linux x64 utilisent la même interface et le même moteur de téléchargement que Windows. FFmpeg, ses sources et licences sont inclus, avec les boîtes de dialogue natives et le stockage sécurisé du système. Les paquets Mac sont signés ad hoc, sans notarisation Apple. Consultez le guide pour les prérequis et les limites des tests.

[Guide / English](../../cross-platform.md)

## 3.9.0 — 2026-11-01

### Gestion des torrents

Prise en charge des liens magnet du navigateur, du glisser-déposer de fichiers torrent et des suggestions du presse-papiers. Le partage après téléchargement et les connexions entrantes sont deux options distinctes, désactivées par défaut. Analyse de plusieurs fichiers, déplacement et renommage des dossiers ; Tout arrêter interrompt aussi le partage.

[Guide / English](../../user-guide.md#download-torrents)

## 3.8.0 — 2026-11-01

### Ouvrir des torrents depuis Windows

Ouvrez les fichiers .torrent depuis l’Explorateur et les liens magnet depuis le navigateur pour les vérifier. L’inscription facultative dans Windows préserve les applications par défaut et les éléments en attente après redémarrage. La sécurité des torrents a été renforcée : un magnet sans métadonnées en cache nécessite un tracker, sinon utilisez un fichier .torrent. Des tests de régression couvrent la protection existante contre les conflits de noms de fichiers.

## 3.7.0 — 2026-11-01

### Téléchargements torrent

Fichiers torrent et liens magnet avec sélection des fichiers, pause, reprise et récupération des données vérifiées. Désactivés par défaut ; activation et contrôle des envois dans les préférences. Un proxy actif suspend les torrents et les envois cessent à la fin du téléchargement. Inclut les correctifs 3.6.1 et le programme auxiliaire torrent.

### Intégration de la version

Le guide, le README, le site et les vérifications du programme d’installation ont été mis à jour. Après l’ajout du premier torrent, le profil nécessite la version 3.7.0 ou ultérieure pour empêcher les anciennes versions de modifier les tâches torrent. Activer la fonction seule ne met pas le profil à niveau.

## 3.6.1 — 2026-10-31

### Réduction des dépendances et approbation des extensions

Les verrous de fichiers intégrés à Rust remplacent fs2 et suppriment l'ancienne dépendance winapi, sans changer le comportement des verrous et de l'attente. Les mises à jour ajoutant des tâches, y compris en remplaçant un identifiant de tâche, exigent désormais une approbation même si l'extension est désactivée.

## 3.6.0 — 2026-10-31

### Extensions

La nouvelle page Extensions remplace Scripts et propose les onglets Installées, Scripts, Règles et Historique d’exécution. Une extension est un seul fichier .de-extension.json qui regroupe des lecteurs de site, des fournisseurs de téléchargement et des tâches d’automatisation. L’installation se fait uniquement depuis un fichier local ; les éditeurs ne sont pas vérifiés. Une vérification indique ce que l’extension peut faire, elle démarre désactivée et une mise à jour doit demander l’autorisation avant tout nouvel accès. Son accès au web est limité aux hôtes déclarés. Après l’installation de la première extension, les anciennes versions ne peuvent plus écrire dans ce profil.

## 3.5.2 — 2026-10-30

### Rechercher les mises à jour au lancement

Activé par défaut, avec une vérification à chaque ouverture de l’application. Une nouvelle version propose une mise à jour ou un report. Les erreurs réseau n’ouvrent pas de fenêtre. Désactivation possible dans les Préférences. Téléchargez et installez les mises à jour depuis la page officielle des versions GitHub.

## 3.5.1 — 2026-10-29

### Sécurité des fournisseurs Lua

- Resolve/refresh et transform/finish s’exécutent dans des processus aux capacités séparées. Le processeur ne reçoit jamais `xd.fetch`, même au chargement du code. Utilisez `xd.phase` pour l’initialisation par phase ; les variables locales du résolveur ne sont pas transférées.
- Les plans enregistrés ne conservent que la taille, les empreintes et l’identifiant de transformation. Les URL résolues sont renouvelées au besoin ; le code figé pour une tâche est protégé par DPAPI pour l’utilisateur Windows actuel. La migration atomique préserve les liens des points de reprise et bloque les écritures des anciennes versions.
- `xd.key` et `scripts protect-key`, qui lit la clé depuis stdin redirigé, fournissent des handles de clés AES opaques liés au fournisseur. Les clés secrètes n’ont pas à figurer dans le code ou les exports. Les anciennes sauvegardes et les clés déjà écrites dans la bibliothèque ne sont pas effacées ; voir `docs/lua-providers.md`.

### Effacer l’historique

L’effacement de l’historique demande une confirmation indiquant la file et le nombre de téléchargements terminés. Annuler ou fermer conserve l’historique. Les fichiers téléchargés sont conservés.

## 3.5.0 — 2026-10-29

### Lua Provider API 1

Les fournisseurs Lua résolvent les sources, traitent les octets et vérifient les empreintes avec les commandes habituelles de pause et de reprise. Chaque téléchargement conserve sa version du script. Les tests utilisent uniquement des fichiers chiffrés générés localement. Après l’enregistrement d’un fournisseur, les anciennes versions ne peuvent plus écrire dans ce profil.

## 3.4.1 — 2026-10-29

La liste réduit les copies et recherches répétées dans les grandes files. Les petites fenêtres donnent plus de place aux noms de fichiers. Démarrez ou mettez en pause une file près de son état ; le démarrage ignore sa planification. Survolez un état pour lire les détails des nouvelles tentatives et erreurs. Le transfert, la vérification et le format de reprise restent inchangés.

## 3.4.0 — 2026-10-29

### Collection de thèmes

Préférences → Apparence → Personnalisé propose Neon Courier, Reactor Night, Aurora et Moonveil. Réglez le fond et l’accent ou importez un PNG/JPEG. Enregistrer conserve l’aperçu ; Annuler rétablit le thème précédent. Les images restent locales, avec des limites de taille et un traitement en arrière-plan.

### Améliorations des profils et des contrôles

Protection des versions du profil et contrôles d’accès MCP inclus.

## 3.3.3 — 2026-10-28

### Améliorations de l’interface

L’éditeur et les scripts chargés disposent désormais d’onglets distincts. Recherchez ou créez un script dans la liste, puis ouvrez l’éditeur complet depuis l’en-tête Lua ou PowerShell. Enregistrement, exécution/arrêt et journaux facultatifs restent près du code. Les commandes de fichiers sont regroupées dans le menu d’actions de l’éditeur. Le changement de vue conserve le code non enregistré, les réglages et la position du curseur.

### Des actions de téléchargement plus réactives

Les mises à jour des files et des états, les demandes vidéo du navigateur et les ajouts de téléchargements sont traités en arrière-plan pour éviter que le stockage lent ne bloque les clics. Les fenêtres affichent la progression, empêchent les envois en double et conservent les saisies en cas d’échec. Les dossiers s’ouvrent aussi en arrière-plan et les anciens résultats ne remplacent pas la nouvelle file sélectionnée.

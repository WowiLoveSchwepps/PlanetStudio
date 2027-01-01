# Aide

*[English version](help.md)* · [Retour au README](../README.fr.md) · [Guide détaillé](guide.fr.md)

Les réponses aux questions qu'on se pose avant de télécharger, et quoi faire quand ça bloque. Pour apprendre à
te servir de PlanetStudio, suis plutôt [Ta première scène](first-scene.fr.md).

## Avant de télécharger

<a id="compte"></a>

### Est-ce que je risque quelque chose avec mon compte ?

PlanetStudio lit les fichiers du jeu sur ton disque, c'est tout. Il ne les modifie pas, ne touche pas au jeu
quand il tourne, ne se connecte pas à ses serveurs et ne te demande jamais ton compte.

C'est un projet de joueur, sans lien avec Daybreak Game Company : il ne peut rien promettre en son nom.

<a id="internet"></a>

### Est-ce qu'il envoie quelque chose sur Internet ?

Non : tes projets, tes photos et tes vidéos restent sur ton PC. PlanetStudio ne contacte que GitHub, pour savoir
s'il existe une nouvelle version, et pour télécharger une mise à jour ou ffmpeg si tu le demandes. Pour couper la
vérification, décoche **Aide > Vérifier au démarrage**.

<a id="configuration"></a>

### De quoi ai-je besoin ?

- Windows 10 ou 11, en 64 bits. Il n'y a pas de version Mac ni Linux.
- Une carte graphique qui gère Vulkan, avec un pilote à jour.
- Les fichiers de PlanetSide 2, qui est gratuit.

Plus le décor est grand, plus il faut de mémoire.

## Premier lancement

<a id="avertissement"></a>

### Windows affiche un avertissement

« Windows a protégé votre ordinateur » s'affiche pour les programmes peu connus et sans signature payante, comme
PlanetStudio. Si ton zip vient bien de la
[page officielle](https://github.com/WowiLoveSchwepps/PlanetStudio/releases), clique sur **Informations
complémentaires**, puis sur **Exécuter quand même**.

Pour vérifier le fichier, ouvre PowerShell dans le dossier du zip et tape :

```powershell
Get-FileHash PlanetStudio-windows-x64.zip
```

Le résultat doit être le même que dans le fichier `.sha256` publié à côté du zip, majuscules mises à part. S'il est
différent, ne lance pas le programme et télécharge-le à nouveau.

<a id="dossier"></a>

### Quel dossier choisir ?

Celui où le jeu est installé. Il contient un dossier `Resources\Assets`.

- **Avec Steam** : dans ta bibliothèque, fais un clic droit sur PlanetSide 2, puis **Gérer > Parcourir les fichiers
  locaux**. C'est en général `Steam\steamapps\common\PlanetSide 2`.
- **Sans Steam** : c'est le dossier choisi quand tu as installé le jeu.

Clique sur **Parcourir…** et choisis-le : il s'ouvre aussitôt.

Avec PlanetStudio 0.13.0, la fenêtre a deux champs à remplir : choisis ce dossier sous **Jeu actuel**, puis le même sous
**Dossier du jeu**.

<a id="version-2019"></a>

### Est-ce que je dois télécharger la version 2019 ?

Non, le jeu actuel suffit. La version 2019 ne sert qu'à retrouver ses personnages, ses armes et ses cartes. Si tu la
veux, suis [ces étapes](../README.fr.md#version-2019).

<a id="introuvables"></a>

### « Fichiers du jeu introuvables dans ce dossier »

Tu as sans doute choisi un dossier trop haut ou trop bas. Le bon contient `Resources\Assets\data_x64_0.pack2`. Si ce
fichier n'existe pas, le jeu n'est pas installé en entier : termine son installation, puis recommence.

<a id="premiere-ouverture"></a>

### La première ouverture est longue

C'est normal : PlanetStudio dresse la liste des fichiers du jeu. Il la garde ensuite, et les ouvertures suivantes sont
plus rapides.

## Dans PlanetStudio

<a id="ca-rame"></a>

### Ça rame

Essaie dans cet ordre :

1. **Affichage > ⚙ Qualité graphique…**, puis le préréglage **Aperçu**.
2. Baisse la **résolution de la vue** dans la même fenêtre.
3. Recharge le décor avec un **Rayon** plus petit, ou sans la **Végétation**.

Les deux premiers réglages ne changent que la vue : tes photos et tes vidéos gardent la meilleure qualité.

<a id="mauvaise-camera"></a>

### Ma vidéo ne montre pas ce que je vois

La vidéo vient de la caméra de prise 🎥, pas de ta vue de travail 🛠. Appuie sur `C` pour voir ce qu'elle filme, ou
clique sur **📷 Placer la prise ici** pour l'amener là où tu es. Tout est expliqué dans
[Deux caméras](guide.fr.md#deux-cameras).

<a id="trop-sombre"></a>

### Mon personnage est tout sombre

Il est à l'ombre d'un arbre, d'un bâtiment ou du relief. Change l'heure, déplace-le, ou décoche **Le décor ombre les
personnages** dans le menu **Affichage** (voir [Ombres](guide.fr.md#ombres)).

<a id="pas-de-son"></a>

### Je n'entends rien

Seuls les tirs, les impacts, les grenades et les pas font du bruit : une scène sans rien de tout ça est muette. Sinon,
vérifie le volume avec le bouton **🔊**, à côté de Boucle.

<a id="clics"></a>

### Mes clics ne marchent pas dans un coin de la fenêtre

Un autre programme y affiche sans doute une fenêtre invisible. L'overlay de NVIDIA le fait parfois, en haut à droite de
l'écran. Coupe-le dans l'application NVIDIA, ou déplace ce que tu veux cliquer.

<a id="pas-enregistre"></a>

### J'ai fermé sans enregistrer

Regarde dans `Documents\PlanetStudio`. PlanetStudio enregistre tout seul toutes les 2 minutes et à la fermeture. Un projet
qui n'a pas encore de nom s'appelle `sans_titre_1.psproj`, `sans_titre_2.psproj`…

## Photos et vidéos

<a id="ou-sont-mes-videos"></a>

### Où sont mes photos et mes vidéos ?

Dans `Documents\PlanetStudio\rendu`, sauf si tu as changé **Dossier** dans la fenêtre Exporter. Après un export,
**📂 Ouvrir le dossier** t'y emmène.

<a id="export-long"></a>

### L'export est long

Par défaut, chaque image est calculée deux fois plus grande, en qualité **Rendu final**. Pour un simple essai, baisse le
**Suréchantillonnage** ou décoche **Rendu final**, sous **Qualité du rendu**. Tu peux continuer à travailler pendant ce
temps (voir [Fenêtre Exporter](guide.fr.md#fenetre-exporter)).

<a id="ffmpeg"></a>

### C'est quoi ffmpeg, et est-ce qu'il me le faut ?

C'est un programme gratuit qui encode les vidéos. Tu n'en as pas besoin pour le H.264, l'AV1, les GIF et les images. Il te
le faut pour le HEVC, et il permet d'encoder avec la carte graphique, ce qui est plus rapide. La fenêtre Exporter propose
de le télécharger (environ 120 Mo), jamais sans ton accord.

## Mises à jour et contact

<a id="mettre-a-jour"></a>

### Comment le mettre à jour ?

Quand une nouvelle version existe, une fenêtre te le dit au démarrage : clique sur **Mettre à jour**. Pour vérifier
toi-même, va dans **Aide > Rechercher des mises à jour**. Tes projets et tes réglages sont gardés.

<a id="desinstaller"></a>

### Comment le désinstaller ?

Supprime le dossier où tu as décompressé le zip. Pour tout effacer, supprime aussi `%APPDATA%\PlanetStudio` (tes réglages)
et `%LOCALAPPDATA%\PlanetStudio` (ffmpeg et les mises à jour). Tes projets et tes vidéos sont dans
`Documents\PlanetStudio` : garde ce dossier si tu y tiens. Le jeu, lui, n'a pas changé.

<a id="contact"></a>

### Ma question n'est pas ici, ou j'ai trouvé un bug

Demande sur le [Discord](https://discord.gg/PmNbcgfnD), ou ouvre un
[ticket sur GitHub](https://github.com/WowiLoveSchwepps/PlanetStudio/issues). Dis ce que tu faisais, ta version de
PlanetStudio (elle est dans le menu Aide) et ta carte graphique, et joins une capture d'écran : la réponse viendra plus vite.

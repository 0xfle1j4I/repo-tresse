"""Tournage de la vidéo d'installation Windows, piloté depuis l'hôte (voir storyboard.md).

    python3 -I -B tournage.py <plan>          # filme un plan : une prise <plan>.ts
    python3 -I -B tournage.py essai <plan>    # mêmes gestes, sans filmer

Une prise par plan : la capture (gdigrab, dans la session de l'utilisateur, sans fenêtre) démarre,
les gestes passent par vm.py (souris et clavier QMP), la capture s'arrête et la prise est
rapatriée. Entre deux plans, une image de contrôle (`vm.capture`) vérifie l'état de l'écran :
rien ne bouge à l'écran pendant ce temps, la coupure ne se voit pas au montage.

Coordonnées relevées le 2026-12-15 (Windows 11, 1920x1080, Edge maximisé, zoom 125 % sur
github.com) : à relever de nouveau si l'écran change.

Le rapatriement passe par le réseau de libvirt : sur l'hôte, un récepteur doit accepter
`curl.exe -T <fichier> http://192.168.122.1:8766/<nom>` (PUT) et l'écrire dans le dossier des prises.
"""

import contextlib
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "commun"))
import vm  # noqa: E402

COMPTE = os.environ.get("TRESSE_COMPTE", r"THE75\unsafe")
DOSSIER_VM = r"C:\tresse-tournage"
RECEPTEUR = "http://192.168.122.1:8766"
PRISES = os.environ.get("TRESSE_PRISES", ".")


def _ffmpeg_tourne():
    return vm.cmd("tasklist /fo csv /nh | findstr /i ffmpeg.exe", 30)[0] == 0


@contextlib.contextmanager
def prise(nom, filmer=True):
    """Filme ce qui se passe dans le bloc `with` (rien si `filmer` est faux)."""
    if not filmer:
        yield
        return
    vm.ecrire(DOSSIER_VM + r"\capture.cmd",
              open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "capture.cmd"),
                   encoding="utf-8").read().replace("\n", "\r\n"))
    vm.session("TresseCapture", rf"conhost.exe --headless {DOSSIER_VM}\capture.cmd {nom}", COMPTE)
    for _ in range(20):
        if _ffmpeg_tourne():
            break
        time.sleep(0.5)
    else:
        raise RuntimeError("la capture n'a pas démarré")
    time.sleep(1.5)  # premières images : écran immobile, coupé au montage
    try:
        yield
        time.sleep(1.0)
    finally:
        vm.cmd("taskkill /f /im ffmpeg.exe", 30)
        time.sleep(1)
        recue = os.path.join(PRISES, f"{nom}.ts")
        avant = os.path.getmtime(recue) if os.path.exists(recue) else 0
        # Juger sur le fichier reçu : l'agent invité peut rendre la sortie d'une ancienne commande
        # dont le numéro de processus a été réutilisé par Windows (constaté le 2026-12-15).
        vm.cmd(rf"curl.exe -s -T {DOSSIER_VM}\prise\{nom}.ts {RECEPTEUR}/{nom}.ts", 600)
        if not os.path.exists(recue) or os.path.getmtime(recue) <= avant or not os.path.getsize(recue):
            raise RuntimeError(f"{nom}.ts n'est pas arrivé dans {PRISES}")
        print(f"[+] {nom}.ts")


# Les plans : chacun part de l'état laissé par le précédent (storyboard.md).
PLANS = {}


def plan(nom):
    def enregistrer(fonction):
        PLANS[nom] = fonction
        return fonction
    return enregistrer


@plan("1-copier")
def _copier(m):
    """README ouvert sur #installer, souris au repos à droite : bouton Copier du bloc Windows."""
    time.sleep(0.8)
    m.clic(1251, 493, pause=0.6)
    time.sleep(1.6)


@plan("2-powershell")
def _powershell(m):
    """Menu Démarrer, "powershell", Entrée : fenêtre ordinaire."""
    m.clic(782, 1054, pause=0.4)
    time.sleep(1.2)
    vm.taper("powershell", 0.11)
    time.sleep(1.5)
    vm.touches("ret")
    time.sleep(4)


@plan("3-coller")
def _coller(m):
    """Ctrl+V, Entrée ; attend la fin de l'installation (dossier et désinstalleur en place)."""
    vm.touches("ctrl", "v")
    time.sleep(1.4)
    vm.touches("ret")
    # cmd.exe perd le code de sortie d'un tube dans un bloc if : deux tests séparés.
    fin = time.time() + 300
    while time.time() < fin:
        installe = vm.cmd(r"dir /b C:\Users\unsafe\AppData\Local\Tresse\uninstall.exe", 30)[0] == 0
        if installe and vm.cmd("tasklist /fo csv /nh | findstr /i x64-setup.exe", 30)[0] != 0:
            break
        time.sleep(1)
    time.sleep(3)


@plan("4-ouvrir")
def _ouvrir(m):
    """Ferme PowerShell, menu Démarrer, "tresse", Entrée ; attend la fenêtre de Tresse."""
    m.clic(1296, 228, pause=0.4)
    time.sleep(1.2)
    m.clic(782, 1054, pause=0.4)
    time.sleep(1.2)
    vm.taper("tresse", 0.12)
    time.sleep(1.5)
    vm.touches("ret")
    time.sleep(7)


@plan("5a-reglages")
def _reglages(m):
    """Icône Réglages de la fenêtre principale."""
    time.sleep(0.6)
    m.clic(1472, 190, pause=0.5)
    time.sleep(2.5)


@plan("5b-navigateur")
def _navigateur(m):
    """Onglet Navigateur des Réglages."""
    time.sleep(0.5)
    m.clic(1022, 356, pause=0.4)
    time.sleep(2.0)


@plan("5c-ajouter")
def _ajouter(m):
    """Ajouter l'extension, en face de Microsoft Edge."""
    time.sleep(0.5)
    m.clic(1224, 680, pause=0.5)
    time.sleep(3.0)


@plan("6a-page")
def _page(m):
    """Edge s'ouvre sur un nouvel onglet (flouté au montage : actualités, météo) ; la barre
    d'adresse a le focus : Ctrl+V (edge://extensions, copié par Tresse), Entrée."""
    time.sleep(0.4)
    vm.touches("ctrl", "v")
    time.sleep(1.0)
    vm.touches("ret")
    time.sleep(2.5)


@plan("6b-developpeur")
def _developpeur(m):
    """Mode développeur (en bas à gauche), puis "Charger l'extension décompressée"."""
    time.sleep(0.4)
    m.clic(272, 972, pause=0.5)
    time.sleep(1.5)
    m.clic(760, 202, pause=0.6)
    time.sleep(3.0)


@plan("6c-tresse")
def _tresse(m):
    """Icône de Tresse dans la barre des tâches (deux fenêtres : aperçus). Le premier clic après
    le sélecteur de dossier peut ne rien ouvrir : recliquer hors prise jusqu'aux aperçus, le
    montage enchaîne sur 6d."""
    time.sleep(0.4)
    m.clic(1160, 1054, pause=0.4)
    time.sleep(1.8)


@plan("6d-apercu")
def _apercu(m):
    """Aperçu "Réglages - Tresse" : la fenêtre des Réglages revient au premier plan."""
    time.sleep(0.5)
    m.clic(1250, 940, pause=0.6)
    time.sleep(2.0)


@plan("6e-chemin")
def _chemin(m):
    """Étapes affichées pour Edge ; "Copier le chemin"."""
    time.sleep(1.2)
    m.clic(1220, 712, pause=0.6)
    time.sleep(1.8)


@plan("6f-dossier")
def _dossier(m):
    """Retour au sélecteur (barre de titre), Ctrl+L, Ctrl+V, Entrée, "Sélectionner un dossier"."""
    time.sleep(0.4)
    m.clic(500, 14, pause=0.4)
    time.sleep(0.8)
    vm.touches("ctrl", "l")
    time.sleep(0.6)
    vm.touches("ctrl", "v")
    time.sleep(1.0)
    vm.touches("ret")
    time.sleep(1.5)
    m.clic(754, 500, pause=0.6)
    time.sleep(3.0)


@plan("7a-extensions")
def _extensions(m):
    """Edge n'épingle pas une extension chargée : menu Extensions (pièce de puzzle)."""
    time.sleep(1.0)
    m.clic(1667, 60, pause=0.5)
    time.sleep(1.8)


@plan("7b-relie")
def _relie(m):
    """Épingle Tresse (punaise), puis ouvre l'extension : "Relié à Tresse"."""
    time.sleep(0.5)
    m.clic(1614, 222, pause=0.5)
    time.sleep(1.2)
    m.clic(1380, 222, pause=0.5)
    time.sleep(3.0)


@plan("8a-youtube")
def _youtube(m):
    """Ferme la fenêtre de l'extension, ouvre Big Buck Bunny (chaîne Blender, CC BY 3.0).
    Suggestions de la barre d'adresse floutées au montage."""
    time.sleep(0.8)
    vm.touches("esc")
    time.sleep(0.6)
    vm.touches("ctrl", "l")
    time.sleep(0.5)
    vm.taper("youtube.com/watch?v=aqz-KE-bpKQ", 0.06)
    time.sleep(0.6)
    vm.touches("ret")
    time.sleep(7)
    # Pause (touche multimédia, sans changer de fenêtre) : la lecture 1080p60 décodée sans GPU
    # sature la VM, et la capture n'écrit plus rien (prise vide le 2026-12-15).
    vm.touches("audioplay")
    time.sleep(1.5)


@plan("8b-telecharger")
def _telecharger(m):
    """Survol du lecteur, bouton "Télécharger cette vidéo" ; Tresse analyse la page (l'extension
    l'a déjà demandée au chargement : analyse anticipée). Au premier usage, Tresse installe d'abord
    les outils vidéo (2 à 3 min dans la VM) : les installer avant de filmer, la légende le dit."""
    time.sleep(0.5)
    m.aller(1000, 520, 0.9)
    time.sleep(1.4)
    m.clic(1194, 172, pause=0.7)
    time.sleep(25)


@plan("9-qualite")
def _qualite(m):
    """Qualité HD (720p), puis Télécharger."""
    time.sleep(1.0)
    m.clic(1120, 500, pause=0.5)
    time.sleep(1.2)
    m.clic(1206, 796, pause=0.6)
    time.sleep(4.0)


@plan("10a-suivi")
def _suivi(m):
    """Suivi du téléchargement jusqu'à la fenêtre "Téléchargement terminé" (fichier final rangé
    dans Téléchargements\\Tresse\\Vidéos ; accéléré au montage)."""
    fin = time.time() + 900
    while time.time() < fin:
        code, sortie = vm.cmd(r"dir /s /b C:\Users\unsafe\Downloads\Tresse\*Bunny*.mp4", 60)
        if code == 0 and ".mp4" in sortie and ".part" not in sortie and ".f" not in sortie.split("Bunny")[-1]:
            break
        time.sleep(2)
    time.sleep(5)


@plan("10b-dossier")
def _ouvrir_dossier(m):
    """Fenêtre "Téléchargement terminé" : Ouvrir le dossier (l'Explorateur montre la vidéo)."""
    time.sleep(1.5)
    m.clic(774, 646, pause=0.6)
    time.sleep(4.0)


@plan("10c-video")
def _video(m):
    """L'Explorateur met 3 à 4 s à se dessiner (fin de 10b) : plan sur la vidéo rangée."""
    time.sleep(0.8)
    m.aller(840, 411, 0.9)
    time.sleep(2.5)


if __name__ == "__main__":
    arguments = sys.argv[1:]
    filmer = not (arguments and arguments[0] == "essai")
    if not filmer:
        arguments = arguments[1:]
    if len(arguments) != 1 or arguments[0] not in PLANS:
        sys.exit(__doc__ + "\nPlans : " + ", ".join(PLANS))
    souris = vm.Souris(os.path.join(PRISES, "souris.txt"))
    with prise(arguments[0], filmer):
        PLANS[arguments[0]](souris)

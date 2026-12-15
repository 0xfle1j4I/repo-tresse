"""Tournage de la vidéo d'installation Linux (Mint 22.3, Xfce), piloté depuis l'hôte (storyboard.md).

    python3 -I -B tournage.py <plan>          # filme un plan : une prise <plan>.ts
    python3 -I -B tournage.py essai <plan>    # mêmes gestes, sans filmer

Comme pour Windows (video/installation-windows/tournage.py) : une prise par plan, gestes par QMP
(tablette USB de la VM), image de contrôle entre deux plans. La capture est faite dans la VM, puis
rapatriée par le réseau de libvirt : sur l'hôte, un récepteur doit accepter
`curl -T <fichier> http://192.168.122.1:8766/<nom>` (PUT).

Capture par kmsgrab (image envoyée à l'écran, en root), pas par x11grab : la lecture de l'écran par
le serveur X (x11grab, xwd) perd une fenêtre ouverte entièrement au-dessus d'une autre fenêtre de la
même application (Réglages sur la fenêtre principale : transparente ou noire), alors que l'écran
l'affiche (constaté le 2026-12-15, Mint 22.3 Xfce, avec ou sans compositeur). Pour le tournage, la
VM est en affichage 2D (virtio sans 3D : avec virgl, le plan KMS n'est pas l'écran) et le serveur X
dessine le pointeur dans l'image (`/etc/X11/xorg.conf.d/20-tournage-tresse.conf`, SWcursor) ; les
deux sont à remettre après le tournage (storyboard.md).

Le mot de passe de sudo n'est jamais tapé par ce script : au plan 2, le propriétaire de la VM le
tape lui-même dans le terminal (console de la VM dans virt-manager), pendant que la capture tourne ;
le plan attend que le paquet soit installé. sudo abandonne au bout de 5 minutes sans réponse.

Coordonnées relevées le 2026-12-15 (écran 1920x1080) : à relever de nouveau si l'écran change.
"""

import contextlib
import os
import re
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "commun"))
os.environ.setdefault("TRESSE_VM", "linuxMint")
import vm  # noqa: E402

RECEPTEUR = "http://192.168.122.1:8766"
PRISES = os.environ.get("TRESSE_PRISES", ".")
DOSSIER_VM = "/tmp/tresse-prises"


def _capture_tourne():
    # "[f]fmpeg" : le motif ne se reconnaît pas lui-même dans la ligne de commande du `sh -c`
    # qui lance pgrep (sinon la capture semble tourner alors que ffmpeg a échoué, 2026-12-15).
    return vm.sh("pgrep -f '[f]fmpeg.*kmsgrab' >/dev/null", 30)[0] == 0


def _session_prete():
    """Écran en 1920x1080 et session de l'utilisateur au premier plan : la console de virt-manager
    redimensionne l'écran à sa fenêtre, et light-locker verrouille la session restée inactive
    10 min (déverrouillée ici par loginctl, sans mot de passe). Le minuteur de veille repart à
    zéro à chaque prise (aucun réglage changé)."""
    session = ("$(loginctl list-sessions --no-legend | awk '$3 == \"unsafe\" {print $1; exit}')")
    if vm.sh(f"loginctl show-session {session} -p Active --value", 30)[1].strip() != "yes":
        vm.sh(f"loginctl unlock-session {session}; chvt 7; sleep 2", 30)
    taille = vm.sh_x("xset s reset; xset dpms force on; "
                     "xrandr --output Virtual-1 --mode 1920x1080; sleep 1; "
                     "xdpyinfo | awk '/dimensions:/ {print $2}'", delai=30)[1].strip()
    if taille != "1920x1080":
        raise RuntimeError(f"écran de la VM en {taille}, pas en 1920x1080")


@contextlib.contextmanager
def prise(nom, filmer=True):
    """Filme ce qui se passe dans le bloc `with` (rien si `filmer` est faux)."""
    if not filmer:
        yield
        return
    _session_prete()
    vm.sh(f"mkdir -p {DOSSIER_VM} && carte=$(ls /dev/dri/card* | head -1) && (setsid ffmpeg "
          "-hide_banner -loglevel error -y -device $carte -f kmsgrab -framerate 30 -i - "
          "-vf hwdownload,format=bgr0 -c:v libx264 -preset ultrafast -crf 16 -pix_fmt yuv420p "
          f"-flush_packets 1 -f mpegts {DOSSIER_VM}/{nom}.ts </dev/null >/dev/null "
          f"2>{DOSSIER_VM}/{nom}.log &)", 30)
    for _ in range(20):
        if _capture_tourne():
            break
        time.sleep(0.5)
    else:
        raise RuntimeError("la capture n'a pas démarré")
    time.sleep(1.5)  # premières images : écran immobile, coupé au montage
    try:
        yield
        time.sleep(1.0)
    finally:
        vm.sh("pkill -INT -f '[f]fmpeg.*kmsgrab'; sleep 1.5", 30)
        recue = os.path.join(PRISES, f"{nom}.ts")
        avant = os.path.getmtime(recue) if os.path.exists(recue) else 0
        vm.sh(f"curl -s -T {DOSSIER_VM}/{nom}.ts {RECEPTEUR}/{nom}.ts", 600)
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
    """README ouvert sur #linux (zoom 120 %), souris au repos à droite : bouton Copier du bloc."""
    time.sleep(0.8)
    m.aller(1100, 312, 0.9)
    time.sleep(0.3)
    m.clic(1244, 306, pause=0.6)
    time.sleep(1.6)


def _installation_finie():
    _, sortie = vm.sh("dpkg-query -W -f='${Status}' tresse 2>/dev/null; "
                         "pgrep -x apt-get >/dev/null && echo ' apt'; pgrep -x dpkg >/dev/null && echo ' dpkg'", 30)
    return sortie.strip() == "install ok installed"


@plan("2-installer")
def _installer(m):
    """Terminal (Ctrl+Alt+T), police agrandie pour cette fenêtre seulement (Ctrl et + du pavé
    numérique, deux fois), Ctrl+Maj+V, Entrée. Le script télécharge le .deb, vérifie l'empreinte,
    puis sudo demande le mot de passe : le propriétaire le tape dans la console de la VM (un clic
    dans le terminal d'abord). Attend la fin de l'installation (15 min au plus)."""
    time.sleep(0.6)
    vm.touches("ctrl", "alt", "t")
    time.sleep(2.2)
    vm.touches("ctrl", "kp_add")
    time.sleep(0.5)
    vm.touches("ctrl", "kp_add")
    time.sleep(1.0)
    vm.touches("ctrl", "shift", "v")
    time.sleep(1.4)
    vm.touches("ret")
    fin = time.time() + 900
    while time.time() < fin and not _installation_finie():
        time.sleep(1)
    if not _installation_finie():
        raise RuntimeError("Tresse n'est pas installé au bout de 15 minutes")
    time.sleep(4)
    # Le clic du propriétaire dans la console a déplacé le pointeur : le reprendre là où il est.
    position = vm.sh_x("xdotool getmouselocation --shell", delai=30)[1]
    valeurs = dict(l.split("=", 1) for l in position.split() if "=" in l)
    m.x, m.y = int(valeurs["X"]), int(valeurs["Y"])
    m._retenir()


@plan("3-ouvrir")
def _ouvrir(m):
    """Terminal déjà fermé (le montage enchaîne sur la fin de l'installation) : menu des
    applications (en bas à gauche), "tresse", Entrée ; attend la fenêtre de Tresse."""
    time.sleep(0.6)
    m.clic(16, 1064, pause=0.4)
    time.sleep(1.2)
    vm.taper("tresse", 0.12)
    time.sleep(1.5)
    vm.touches("ret")
    time.sleep(7)


@plan("4a-reglages")
def _reglages(m):
    """Icône Réglages de la fenêtre principale."""
    time.sleep(0.6)
    m.clic(1474, 218, pause=0.5)
    time.sleep(2.5)


@plan("4b-navigateur")
def _navigateur(m):
    """Onglet Navigateur des Réglages."""
    time.sleep(0.5)
    m.clic(994, 382, pause=0.4)
    time.sleep(2.0)


@plan("4c-ajouter")
def _ajouter(m):
    """Ajouter l'extension, en face de Firefox : Tresse ouvre about:debugging dans Firefox et
    copie le chemin de l'extension."""
    time.sleep(0.5)
    m.clic(1225, 562, pause=0.5)
    time.sleep(4.0)


@plan("5-module")
def _module(m):
    """about:debugging (Firefox en anglais dans la VM) : "Load Temporary Add-on...", puis dans le
    sélecteur GTK : Ctrl+L, Ctrl+V (chemin copié par Tresse), Entrée."""
    time.sleep(0.8)
    m.clic(870, 332, pause=0.5)
    time.sleep(2.5)
    vm.touches("ctrl", "l")
    time.sleep(0.6)
    vm.touches("ctrl", "v")
    time.sleep(1.2)
    vm.touches("ret")
    time.sleep(3.5)


@plan("6a-extensions")
def _extensions(m):
    """Menu Extensions de Firefox (pièce de puzzle, en haut à droite)."""
    time.sleep(1.0)
    m.clic(1862, 98, pause=0.5)
    time.sleep(1.8)


@plan("6b-relie")
def _relie(m):
    """Entrée Tresse du menu Extensions : sa fenêtre s'ouvre ("Relié à Tresse")."""
    time.sleep(0.5)
    m.clic(1570, 185, pause=0.5)
    time.sleep(3.0)


@plan("7a-youtube")
def _youtube(m):
    """Ferme la fenêtre de l'extension, ouvre Big Buck Bunny (chaîne Blender, CC BY 3.0). Firefox
    bloque la lecture automatique : un clic sur le lecteur la lance, un second la met en pause
    (la lecture décodée sans GPU charge la VM ; avant la lecture, l'élément vidéo n'a pas encore
    sa place et le bouton de Tresse non plus). Suggestions de la barre d'adresse et vignettes de
    YouTube floutées au montage."""
    time.sleep(0.8)
    vm.touches("esc")
    time.sleep(0.6)
    vm.touches("ctrl", "l")
    time.sleep(0.5)
    vm.taper("youtube.com/watch?v=aqz-KE-bpKQ", 0.06)
    time.sleep(0.6)
    vm.touches("ret")
    # La page bouge encore 13 s après son ouverture (en-tête, vignettes, bouton de Tresse).
    time.sleep(15)
    m.clic(688, 566, pause=0.5)
    time.sleep(2.5)
    m.clic(688, 566, pause=0.3)
    time.sleep(1.5)


JOURNAL = "/home/unsafe/.local/share/app.tresse.desktop/journaux/tresse.$(date -u +%F).log"
CONTROLE = os.environ.get("TRESSE_CONTROLE")  # dossier des images de contrôle prises en cours de plan


def _bouton_tresse():
    """Centre de la partie "Télécharger cette vidéo" du bouton de Tresse sur le lecteur (pastille
    #222831 en haut à droite de la vidéo), d'après une capture de l'écran prise depuis l'hôte (non
    filmée) ; None s'il n'est pas affiché. Sa place suit l'élément vidéo de la page."""
    x0, y0, largeur, hauteur = 700, 90, 700, 260
    image = vm.capture_brute(x0, y0, largeur, hauteur)
    # Par ligne, la plus longue suite continue de pixels de la couleur du bouton.
    suites = {}
    for y in range(hauteur):
        debut, meilleure = None, (0, 0, 0)
        for x in range(largeur + 1):
            i = (y * largeur + x) * 3
            proche = x < largeur and all(abs(image[i + k] - c) < 10 for k, c in enumerate((0x22, 0x28, 0x31)))
            if proche and debut is None:
                debut = x
            elif not proche and debut is not None:
                if x - debut > meilleure[0]:
                    meilleure = (x - debut, debut, x - 1)
                debut = None
        if meilleure[0] > 120:
            suites[y] = meilleure
    if not suites:
        return None
    haut, bas = min(suites), max(suites)
    gauche = min(g for _, g, _ in suites.values())
    droite = max(d for _, _, d in suites.values())
    return x0 + gauche + (droite - gauche) * 35 // 100, y0 + (haut + bas) // 2


@plan("7b-telecharger")
def _telecharger(m):
    """Survol du lecteur, bouton "Télécharger cette vidéo" (en haut de la page). Au premier usage,
    Tresse installe d'abord yt-dlp et ffmpeg (accéléré au montage), puis analyse la page."""
    time.sleep(0.5)
    m.aller(700, 520, 0.9)
    time.sleep(1.2)
    bouton = _bouton_tresse()
    if bouton is None:
        raise RuntimeError("bouton de Tresse introuvable sur le lecteur")
    m.clic(*bouton, pause=0.7)
    debut = time.time()
    fin = debut + 420
    vues = 0
    while time.time() < fin:
        if CONTROLE and vues < 3 and time.time() - debut > 8 + 25 * vues:
            vm.capture(os.path.join(CONTROLE, f"7b-{vues}.png"), 50)
            vues += 1
        if vm.sh(f"grep -q 'composants vidéo installés' {JOURNAL}", 30)[0] == 0:
            break
        time.sleep(2)
    time.sleep(20)


@plan("8-qualite")
def _qualite(m):
    """Qualité HD (720p), puis Télécharger."""
    time.sleep(1.0)
    m.clic(1140, 494, pause=0.5)
    time.sleep(1.2)
    m.clic(1214, 825, pause=0.6)
    time.sleep(4.0)


def _video_rangee():
    """Vidéo finale rangée, sans morceau en cours (.part, flux séparés .fNNN avant la fusion)."""
    noms = vm.sh("ls /home/unsafe/Downloads/Tresse/*/ 2>/dev/null", 30)[1].splitlines()
    finale = any("Bunny" in nom and nom.endswith(".mp4") for nom in noms)
    return finale and not any(nom.endswith(".part") or re.search(r"[.]f[0-9]+[.]", nom) for nom in noms)


@plan("9a-suivi")
def _suivi(m):
    """Suivi du téléchargement jusqu'à la fenêtre "Téléchargement terminé" (fichier final rangé
    dans Téléchargements/Tresse/Vidéos ; accéléré au montage)."""
    fin = time.time() + 900
    while time.time() < fin and not _video_rangee():
        time.sleep(2)
    time.sleep(5)


@plan("9b-dossier")
def _dossier(m):
    """"Ouvrir le dossier" dans la fenêtre "Téléchargement terminé" : le gestionnaire de fichiers
    (Nemo sous Mint) montre la vidéo rangée dans Tresse/Vidéos."""
    time.sleep(1.0)
    m.clic(800, 676, pause=0.6)
    time.sleep(6.0)


@plan("9c-video")
def _video(m):
    """Double-clic sur la vidéo : elle s'ouvre dans le lecteur par défaut (Celluloid sous Mint)."""
    time.sleep(0.8)
    m.double(880, 440)
    time.sleep(9.0)


if __name__ == "__main__":
    arguments = sys.argv[1:]
    filmer = not (arguments and arguments[0] == "essai")
    if not filmer:
        arguments = arguments[1:]
    if len(arguments) != 1 or arguments[0] not in PLANS:
        sys.exit(__doc__ + "\nPlans : " + ", ".join(PLANS))
    souris = vm.Souris(os.path.join(PRISES, "souris.txt"))
    # La souris de l'hôte, passée sur la console de virt-manager, déplace aussi celle de la VM :
    # la remettre où le plan précédent l'a laissée, avant de filmer.
    souris.placer(souris.x, souris.y)
    with prise(arguments[0], filmer):
        PLANS[arguments[0]](souris)

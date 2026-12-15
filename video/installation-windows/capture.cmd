@echo off
rem Capture de l'ecran (gdigrab) vers prise\%1.ts, lancee sans fenetre (conhost.exe --headless)
rem dans la session de l'utilisateur. Arret : taskkill /f /im ffmpeg.exe ; MPEG-TS reste lisible
rem coupe net, et -flush_packets ecrit au fil de l'eau.
C:\tresse-tournage\ffmpeg\ffmpeg.exe -hide_banner -loglevel error -y -f gdigrab -framerate 30 -draw_mouse 1 -i desktop -c:v libx264 -preset ultrafast -crf 16 -pix_fmt yuv420p -flush_packets 1 -f mpegts C:\tresse-tournage\prise\%1.ts 2> C:\tresse-tournage\prise\%1.log

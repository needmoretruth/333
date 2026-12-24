#!/usr/bin/sh
# What 333 Standard asks polkit for to be updated: a program of its own, because
# polkit tells programs apart by their path. It can only install a newer version
# that needmoretruth signed (333-install put).
exec /usr/lib/333/333-install put "$@"

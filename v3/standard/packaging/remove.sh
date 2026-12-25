#!/usr/bin/sh
# What 333 Standard asks polkit for to be taken off this computer: a program of its
# own, because polkit tells programs apart by their path (333-install remove).
exec /usr/lib/333/333-install remove

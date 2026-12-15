#!/bin/sh
# usage: check.sh <url>   prints "<status> <url>"
code=$(curl -s -o /dev/null -L --max-time 25 -A "Mozilla/5.0 (link checker)" -w "%{http_code}" -- "$1")
echo "$code $1"

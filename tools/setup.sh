#!/bin/sh
# Sets up an empty store with the whole plan: phase 1 subjects and their sections, videos and weekly
# template, Group Theory, the 42-course curriculum, and the books and lectures for every course.
set -eu
cd "$(dirname "$0")/.."
sh tools/seed.sh
sh tools/seed-v2.sh
sh tools/seed-groups.sh
sh tools/seed-courses.sh
maths resource import resources/catalogue.json

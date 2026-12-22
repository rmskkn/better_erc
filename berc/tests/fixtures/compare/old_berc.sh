#!/bin/sh
# Stands in for an older berc: answers --version, and prints the report $OLD_BERC_REPORT for any check
if [ "$1" = "--version" ]; then
	echo "berc 0.1.0 (fixture)"
else
	cat "$OLD_BERC_REPORT"
	exit 1
fi

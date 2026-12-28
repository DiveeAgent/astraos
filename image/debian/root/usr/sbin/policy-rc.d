#!/bin/sh
# Packages do not start their services themselves: once all of them are there,
# our init looks at what has changed (/etc/apt/apt.conf.d/90astra).
exit 101

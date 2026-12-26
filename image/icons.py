"""Our pictures as a theme of icons, for programs made with other toolkits."""
import os, shutil
OF = {
  "places": {"folder": "folder inode-directory folder-remote folder-publicshare folder-templates folder-recent network-workgroup network-server", "folder-open": "folder-open folder-drag-accept", "folder-home": "user-home folder-home", "folder-desktop": "user-desktop desktop folder-desktop", "folder-documents": "folder-documents", "downloads": "folder-download folder-downloads", "folder-music": "folder-music", "folder-pictures": "folder-pictures folder-images", "folder-videos": "folder-videos folder-video", "folder-apps": "folder-applications", "trash": "user-trash gnome-fs-trash-empty", "trash-full": "user-trash-full"},
  "mimetypes": {"document": "text-x-generic text-plain unknown application-x-generic application-octet-stream x-office-document x-office-spreadsheet x-office-presentation text-x-preview", "doc-image": "image-x-generic", "doc-audio": "audio-x-generic", "doc-video": "video-x-generic", "doc-pdf": "application-pdf", "doc-archive": "package-x-generic application-zip application-x-tar application-x-compressed-tar application-gzip application-x-7z-compressed", "doc-code": "text-x-script text-html text-xml application-javascript application-json", "installer": "application-x-executable application-vnd.debian.binary-package application-x-ms-dos-executable application-vnd.flatpak"},
  "devices": {"disks": "drive-harddisk drive-harddisk-system drive-removable-media drive-optical media-flash"},
  "apps": {"filemanager": "system-file-manager", "terminal": "utilities-terminal", "settings": "preferences-system", "browser": "web-browser", "editor": "accessories-text-editor", "calculator": "accessories-calculator", "market": "system-software-install", "email": "internet-mail", "app": "application-default-icon"},
}
def put(src, to):
    lines = ["[Icon Theme]", "Name=Astra", "Comment=The pictures of astraOS", "Inherits=Adwaita,hicolor", "Directories=" + ",".join("512x512/" + c for c in OF), ""]
    for c, m in OF.items():
        d = f"{to}/512x512/{c}"; os.makedirs(d, exist_ok=True); lines += [f"[512x512/{c}]", "Size=512", "MinSize=8", "MaxSize=512", "Type=Scalable", "Context=" + {"places": "Places", "mimetypes": "MimeTypes", "devices": "Devices", "apps": "Applications"}[c], ""]
        for p, names in m.items():
            n = names.split(); shutil.copyfile(f"{src}/{p}.png", f"{d}/{n[0]}.png")
            for a in n[1:]:
                if os.path.lexists(f"{d}/{a}.png"): os.remove(f"{d}/{a}.png")
                os.symlink(n[0] + ".png", f"{d}/{a}.png")
    open(to + "/index.theme", "w").write("\n".join(lines))
if __name__ == "__main__":
    import sys; put(sys.argv[1], sys.argv[2])

import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

// Lottus AppBox 1.0 Obsidian — Native KDE Plasma 6 Wayland Drag-and-Drop AppImage Manager
// ZERO duplicated window chrome (inherits KWin Aurorae WhiteSur-dark ButtonsOnRight=XIA natively).
ApplicationWindow {
    id: win

    visible: !smokeTestMode
    width: 960
    height: 700
    minimumWidth: 760
    minimumHeight: 540
    title: "Lottus AppBox — Instalador de AppImage"
    color: liquidGlassEnabled ? "#BA0B0714" : "#0B0714"

    readonly property color glassSurface: liquidGlassEnabled ? "#B8130D21" : "#130D21"
    readonly property color glassStrip: liquidGlassEnabled ? "#B8110B1F" : "#110B1F"
    readonly property color glassBorder: liquidGlassEnabled ? "#3D8B5CF6" : "#2A1E47"
    readonly property color glassSpecular: liquidGlassEnabled ? "#20FFFFFF" : "transparent"

    property string searchFilter: ""
    property bool moveOriginalFile: false
    property bool extractAndRunMode: false
    property string confirmDeleteId: ""

    property string harmBackend: "auto"
    property string harmScale: "auto"
    property string harmAppearance: "auto"

    function formatSize(bytes) {
        if (!bytes || bytes <= 0) return "—"
        if (bytes >= 1073741824) return (bytes / 1073741824.0).toFixed(2) + " GB"
        if (bytes >= 1048576) return (bytes / 1048576.0).toFixed(1) + " MB"
        return (bytes / 1024.0).toFixed(0) + " KB"
    }

    function filteredApps() {
        var list = appbox.apps || []
        var q = searchFilter.trim().toLowerCase()
        if (q.length === 0) return list
        var out = []
        for (var i = 0; i < list.length; i++) {
            var item = list[i]
            var hay = ((item.name || "") + " " + (item.id || "") + " " + (item.comment || "")).toLowerCase()
            if (hay.indexOf(q) !== -1) out.push(item)
        }
        return out
    }

    Connections {
        target: appbox
        function onStateChanged() {
            if (appbox.hasPendingInstall && appbox.pendingInspection) {
                win.extractAndRunMode = !!appbox.pendingInspection.recommend_extract_and_run
            }
        }
        function onHarmonizerChanged() {
            if (appbox.harmonizerOpen && appbox.harmonizerTarget) {
                win.harmBackend = appbox.harmonizerTarget.backend || "auto"
                win.harmScale = appbox.harmonizerTarget.scale || "auto"
                win.harmAppearance = appbox.harmonizerTarget.appearance || "auto"
            }
        }
    }

    FileDialog {
        id: appImagePicker
        title: "Selecionar arquivo .AppImage"
        nameFilters: ["Arquivos AppImage (*.AppImage *.appimage)", "Todos os arquivos (*)"]
        onAccepted: appbox.inspectFile(selectedFile)
    }

    // Full-window DropArea so dragging an .AppImage anywhere works seamlessly
    DropArea {
        id: dropZone
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: function(drop) {
            if (drop.hasUrls && drop.urls.length > 0) {
                var list = []
                for (var i = 0; i < drop.urls.length; i++) {
                    list.push(String(drop.urls[i]))
                }
                appbox.inspectFiles(list)
                drop.acceptProposedAction()
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        ScrollView {
            id: mainScroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: mainScroll.availableWidth - 32
                x: 16
                y: 16
                spacing: 16

                // Header
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14

                    Rectangle {
                        Layout.preferredWidth: 44
                        Layout.preferredHeight: 44
                        radius: 12
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: "#A855F7" }
                            GradientStop { position: 1.0; color: "#6D28D9" }
                        }
                        Text {
                            anchors.centerIn: parent
                            text: "A"
                            color: "#FFFFFF"
                            font.pixelSize: 20
                            font.bold: true
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            text: "Lottus AppBox"
                            color: "#F5F0FF"
                            font.pixelSize: 21
                            font.bold: true
                        }
                        Text {
                            text: "Arrastou, soltou, instalou — gerenciador de AppImage no espaço do usuário (sem root, sem daemons)."
                            color: "#A998CF"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                    }

                    Rectangle {
                        radius: 8
                        color: appbox.fuseAvailable ? "#12352C" : "#3A2210"
                        border.color: appbox.fuseAvailable ? "#34D399" : "#F59E0B"
                        implicitWidth: fusePillTxt.implicitWidth + 16
                        implicitHeight: 26
                        Text {
                            id: fusePillTxt
                            anchors.centerIn: parent
                            text: appbox.fuseAvailable ? "✓ FUSE 2/3 pronto" : "⚠ Sem FUSE (modo extração)"
                            color: appbox.fuseAvailable ? "#A7F3D0" : "#FDE68A"
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }
                }

                // Drag-and-Drop Hero Zone
                Rectangle {
                    Layout.fillWidth: true
                    radius: 16
                    implicitHeight: dropCol.implicitHeight + 36
                    color: dropZone.containsDrag ? "#CC25144A" : win.glassSurface
                    border.color: dropZone.containsDrag ? "#C084FC" : (liquidGlassEnabled ? "#528B5CF6" : "#3B2866")
                    border.width: dropZone.containsDrag ? 2 : 1

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        height: 1
                        color: win.glassSpecular
                    }

                    ColumnLayout {
                        id: dropCol
                        anchors.fill: parent
                        anchors.margins: 18
                        spacing: 10

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: dropZone.containsDrag
                                ? "Solte o arquivo .AppImage aqui para inspecionar com segurança"
                                : "Arraste e solte qualquer arquivo .AppImage aqui"
                            color: dropZone.containsDrag ? "#F5F3FF" : "#E9D5FF"
                            font.pixelSize: 16
                            font.bold: true
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: "O Lottus AppBox extrai nome e ícone sem executar o binário, move/copia para ~/Applications/ e integra ao menu KDE Plasma."
                            color: "#9B8AC4"
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        RowLayout {
                            Layout.alignment: Qt.AlignHCenter
                            spacing: 10

                            Button {
                                text: "Selecionar arquivo .AppImage..."
                                enabled: !appbox.busy && !appbox.inspecting
                                implicitHeight: 36
                                leftPadding: 18
                                rightPadding: 18
                                onClicked: appImagePicker.open()
                                background: Rectangle {
                                    radius: 10
                                    color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#FFFFFF"
                                    font.pixelSize: 12
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            BusyIndicator {
                                visible: appbox.inspecting || appbox.busy
                                running: appbox.inspecting || appbox.busy
                                implicitWidth: 24
                                implicitHeight: 24
                            }
                        }
                    }
                }

                // 1-Click Confirmation Card (when dropped, selected, or double-clicked in Dolphin)
                Rectangle {
                    visible: appbox.hasPendingInstall
                    Layout.fillWidth: true
                    radius: 16
                    color: "#19112E"
                    border.color: "#8B5CF6"
                    border.width: 2
                    implicitHeight: confirmCol.implicitHeight + 28

                    ColumnLayout {
                        id: confirmCol
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 12

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 14

                            Rectangle {
                                Layout.preferredWidth: 58
                                Layout.preferredHeight: 58
                                radius: 14
                                color: "#261947"
                                border.color: "#4C3580"

                                Image {
                                    anchors.fill: parent
                                    anchors.margins: 8
                                    fillMode: Image.PreserveAspectFit
                                    visible: !!(appbox.pendingInspection && appbox.pendingInspection.preview_icon_path)
                                    source: (appbox.pendingInspection && appbox.pendingInspection.preview_icon_path)
                                        ? ("file://" + appbox.pendingInspection.preview_icon_path)
                                        : ""
                                }

                                Text {
                                    anchors.centerIn: parent
                                    visible: !(appbox.pendingInspection && appbox.pendingInspection.preview_icon_path)
                                    text: "📦"
                                    font.pixelSize: 26
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 3

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    Text {
                                        text: (appbox.pendingInspection && appbox.pendingInspection.name)
                                            ? appbox.pendingInspection.name
                                            : "Aplicativo AppImage"
                                        color: "#F5F0FF"
                                        font.pixelSize: 17
                                        font.bold: true
                                    }

                                    Rectangle {
                                        visible: !!(appbox.pendingInspection && appbox.pendingInspection.version)
                                        radius: 6
                                        color: "#2C1D54"
                                        implicitWidth: verTxt.implicitWidth + 12
                                        implicitHeight: 20
                                        Text {
                                            id: verTxt
                                            anchors.centerIn: parent
                                            text: "v" + ((appbox.pendingInspection && appbox.pendingInspection.version) ? appbox.pendingInspection.version : "")
                                            color: "#DDD6FE"
                                            font.pixelSize: 10
                                            font.bold: true
                                        }
                                    }

                                    Rectangle {
                                        visible: !!(appbox.pendingInspection && appbox.pendingInspection.already_installed)
                                        radius: 6
                                        color: "#12352C"
                                        border.color: "#34D399"
                                        implicitWidth: updTxt.implicitWidth + 12
                                        implicitHeight: 20
                                        Text {
                                            id: updTxt
                                            anchors.centerIn: parent
                                            text: "Atualização limpa (preserva Harmonizer)"
                                            color: "#A7F3D0"
                                            font.pixelSize: 10
                                            font.bold: true
                                        }
                                    }

                                    Item { Layout.fillWidth: true }
                                }

                                Text {
                                    text: ((appbox.pendingInspection && appbox.pendingInspection.format_label) ? appbox.pendingInspection.format_label : "")
                                        + " • "
                                        + win.formatSize(appbox.pendingInspection ? appbox.pendingInspection.size_bytes : 0)
                                        + " • SHA-256: "
                                        + ((appbox.pendingInspection && appbox.pendingInspection.sha256_short) ? appbox.pendingInspection.sha256_short : "")
                                    color: "#C4B5FD"
                                    font.pixelSize: 11
                                }

                                Text {
                                    text: (appbox.pendingInspection && appbox.pendingInspection.source_path)
                                        ? appbox.pendingInspection.source_path
                                        : ""
                                    color: "#8E7BB8"
                                    font.pixelSize: 10
                                    elide: Text.ElideMiddle
                                    Layout.fillWidth: true
                                }
                            }
                        }

                        // Install Options
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 16

                            CheckBox {
                                id: moveCheck
                                text: "Mover arquivo original para ~/Applications/"
                                checked: win.moveOriginalFile
                                onToggled: win.moveOriginalFile = checked
                                contentItem: Text {
                                    text: moveCheck.text
                                    color: "#D8CCF2"
                                    font.pixelSize: 12
                                    leftPadding: moveCheck.indicator.width + 6
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            CheckBox {
                                id: extractCheck
                                text: "Modo sem FUSE (--appimage-extract-and-run)"
                                checked: win.extractAndRunMode
                                onToggled: win.extractAndRunMode = checked
                                contentItem: Text {
                                    text: extractCheck.text
                                    color: "#D8CCF2"
                                    font.pixelSize: 12
                                    leftPadding: extractCheck.indicator.width + 6
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            Item { Layout.fillWidth: true }
                        }

                        // Action Buttons
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            Button {
                                text: (appbox.pendingInspection && appbox.pendingInspection.already_installed)
                                    ? "Atualizar no Sistema"
                                    : "Instalar no Sistema"
                                enabled: !appbox.busy
                                implicitHeight: 36
                                leftPadding: 18
                                rightPadding: 18
                                onClicked: appbox.installPending(win.moveOriginalFile, win.extractAndRunMode)
                                background: Rectangle {
                                    radius: 10
                                    color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#FFFFFF"
                                    font.pixelSize: 13
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            Button {
                                text: "Cancelar"
                                enabled: !appbox.busy
                                implicitHeight: 36
                                leftPadding: 14
                                rightPadding: 14
                                onClicked: appbox.cancelPending()
                                background: Rectangle {
                                    radius: 10
                                    color: parent.hovered ? "#2B1E4D" : "#1C1333"
                                    border.color: "#3F2B6B"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#D4C8EE"
                                    font.pixelSize: 12
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            Text {
                                visible: appbox.pendingQueueCount > 0
                                text: "+ " + appbox.pendingQueueCount + " arquivo(s) na fila"
                                color: "#C084FC"
                                font.pixelSize: 11
                                font.bold: true
                            }

                            Item { Layout.fillWidth: true }
                        }
                    }
                }

                // Installed AppImages Section Header + Search
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Text {
                        text: "AppImages Instalados (" + appbox.apps.length + ")"
                        color: "#F5F0FF"
                        font.pixelSize: 17
                        font.bold: true
                    }

                    Item { Layout.fillWidth: true }

                    TextField {
                        id: searchBox
                        Layout.preferredWidth: 280
                        placeholderText: "Buscar AppImages instalados..."
                        placeholderTextColor: "#7E6DA8"
                        color: "#F5F0FF"
                        font.pixelSize: 12
                        implicitHeight: 32
                        leftPadding: 12
                        rightPadding: 12
                        onTextChanged: win.searchFilter = text
                        background: Rectangle {
                            radius: 9
                            color: "#160F29"
                            border.color: searchBox.activeFocus ? "#A855F7" : "#302154"
                        }
                    }

                    Button {
                        text: "↻"
                        implicitWidth: 32
                        implicitHeight: 32
                        onClicked: appbox.loadApps()
                        background: Rectangle {
                            radius: 8
                            color: parent.hovered ? "#2B1E4D" : "#18102C"
                            border.color: "#34245C"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#E9D5FF"
                            font.pixelSize: 14
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }

                // Installed AppImages Cards
                Repeater {
                    model: win.filteredApps()

                    delegate: Rectangle {
                        id: card
                        required property var modelData
                        readonly property bool confirmingDelete: win.confirmDeleteId === modelData.id

                        Layout.fillWidth: true
                        radius: 14
                        color: win.glassSurface
                        border.color: modelData.harmonized ? "#8B5CF6" : win.glassBorder
                        implicitHeight: cardRow.implicitHeight + 24

                        RowLayout {
                            id: cardRow
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 12

                            Rectangle {
                                Layout.preferredWidth: 46
                                Layout.preferredHeight: 46
                                radius: 11
                                color: "#1E1436"
                                border.color: "#35245E"

                                Image {
                                    anchors.fill: parent
                                    anchors.margins: 6
                                    fillMode: Image.PreserveAspectFit
                                    visible: !!card.modelData.icon_path
                                    source: card.modelData.icon_path ? ("file://" + card.modelData.icon_path) : ""
                                }

                                Text {
                                    anchors.centerIn: parent
                                    visible: !card.modelData.icon_path
                                    text: (card.modelData.name || "A").slice(0, 1).toUpperCase()
                                    color: "#C084FC"
                                    font.pixelSize: 18
                                    font.bold: true
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    Text {
                                        text: card.modelData.name || card.modelData.id
                                        color: "#F5F0FF"
                                        font.pixelSize: 14
                                        font.bold: true
                                    }

                                    Rectangle {
                                        visible: !!card.modelData.version
                                        radius: 6
                                        color: "#251942"
                                        implicitWidth: vBadge.implicitWidth + 10
                                        implicitHeight: 19
                                        Text {
                                            id: vBadge
                                            anchors.centerIn: parent
                                            text: "v" + (card.modelData.version || "")
                                            color: "#D8CCF2"
                                            font.pixelSize: 10
                                        }
                                    }

                                    Rectangle {
                                        visible: !!card.modelData.harmonized
                                        radius: 6
                                        color: "#12352C"
                                        border.color: "#34D399"
                                        implicitWidth: hBadge.implicitWidth + 10
                                        implicitHeight: 19
                                        Text {
                                            id: hBadge
                                            anchors.centerIn: parent
                                            text: "✓ Harmonizado"
                                            color: "#A7F3D0"
                                            font.pixelSize: 10
                                            font.bold: true
                                        }
                                    }

                                    Rectangle {
                                        visible: !!card.modelData.extract_and_run
                                        radius: 6
                                        color: "#33220E"
                                        implicitWidth: exBadge.implicitWidth + 10
                                        implicitHeight: 19
                                        Text {
                                            id: exBadge
                                            anchors.centerIn: parent
                                            text: "Sem FUSE"
                                            color: "#FDE68A"
                                            font.pixelSize: 10
                                        }
                                    }

                                    Item { Layout.fillWidth: true }
                                }

                                Text {
                                    text: win.formatSize(card.modelData.size_bytes) + " • " + (card.modelData.installed_path || "")
                                    color: "#9B8AC4"
                                    font.pixelSize: 11
                                    elide: Text.ElideMiddle
                                    Layout.fillWidth: true
                                }
                            }

                            // 3 Clean Actions: Abrir, Compatibilidade Visual, Desinstalar
                            RowLayout {
                                spacing: 8

                                Button {
                                    text: "Abrir"
                                    enabled: !appbox.busy
                                    implicitHeight: 30
                                    leftPadding: 12
                                    rightPadding: 12
                                    onClicked: appbox.launchApp(card.modelData.id)
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#FFFFFF"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }

                                Button {
                                    text: "Compatibilidade Visual"
                                    enabled: !appbox.busy
                                    implicitHeight: 30
                                    leftPadding: 11
                                    rightPadding: 11
                                    onClicked: appbox.openHarmonizerForApp(card.modelData.desktop_id, card.modelData.name)
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#33215E" : "#21163D"
                                        border.color: "#5B3E9E"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#E9D5FF"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }

                                Button {
                                    visible: !card.confirmingDelete
                                    text: "Desinstalar"
                                    enabled: !appbox.busy
                                    implicitHeight: 30
                                    leftPadding: 11
                                    rightPadding: 11
                                    onClicked: win.confirmDeleteId = card.modelData.id
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#5B1E31" : "#3A1523"
                                        border.color: "#7F1D3A"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#FECDD3"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }

                                Button {
                                    visible: card.confirmingDelete
                                    text: "Confirmar"
                                    enabled: !appbox.busy
                                    implicitHeight: 30
                                    leftPadding: 11
                                    rightPadding: 11
                                    onClicked: {
                                        win.confirmDeleteId = ""
                                        appbox.removeApp(card.modelData.id)
                                    }
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#DC2626" : "#B91C1C"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#FFFFFF"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }

                                Button {
                                    visible: card.confirmingDelete
                                    text: "Não"
                                    implicitHeight: 30
                                    leftPadding: 10
                                    rightPadding: 10
                                    onClicked: win.confirmDeleteId = ""
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#2B1E4D" : "#1C1333"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#D4C8EE"
                                        font.pixelSize: 11
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                        }
                    }
                }

                // Empty State
                Rectangle {
                    visible: win.filteredApps().length === 0
                    Layout.fillWidth: true
                    radius: 14
                    color: win.glassStrip
                    border.color: win.glassBorder
                    implicitHeight: 84

                    Text {
                        anchors.centerIn: parent
                        text: appbox.apps.length === 0
                            ? "Nenhum AppImage instalado ainda. Arraste um arquivo .AppImage acima ou dê clique duplo no Dolphin."
                            : "Nenhum AppImage encontrado para '" + win.searchFilter + "'."
                        color: "#9B8AC4"
                        font.pixelSize: 12
                    }
                }

                Item { implicitHeight: 12 }
            }
        }

        // Bottom Status Strip
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 34
            color: win.glassStrip

            Rectangle {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: 1
                color: win.glassBorder
            }

            Text {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                verticalAlignment: Text.AlignVCenter
                text: appbox.statusBanner
                color: appbox.statusError ? "#FCA5A5" : "#D8CCF2"
                font.pixelSize: 11
                elide: Text.ElideRight
            }
        }
    }

    // Inline Lottus App Harmonizer Overlay Sheet (adjust Wayland/X11, Scale & Appearance directly!)
    Rectangle {
        visible: appbox.harmonizerOpen
        anchors.fill: parent
        color: "#CC07040E"

        MouseArea {
            anchors.fill: parent
            onClicked: appbox.closeHarmonizer()
        }

        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 64, 520)
            implicitHeight: harmSheetCol.implicitHeight + 36
            radius: 16
            color: "#150E26"
            border.color: "#8B5CF6"
            border.width: 1

            MouseArea { anchors.fill: parent }

            ColumnLayout {
                id: harmSheetCol
                anchors.fill: parent
                anchors.margins: 18
                spacing: 12

                Text {
                    text: "Compatibilidade Visual — " + ((appbox.harmonizerTarget && appbox.harmonizerTarget.name) ? appbox.harmonizerTarget.name : "")
                    color: "#F5F0FF"
                    font.pixelSize: 16
                    font.bold: true
                }

                Text {
                    text: "Ajuste o modo de exibição ou escala deste AppImage via Lottus App Harmonizer (100% reversível)."
                    color: "#B9A8DC"
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                GridLayout {
                    Layout.fillWidth: true
                    columns: 2
                    rowSpacing: 10
                    columnSpacing: 12

                    Text { text: "Renderização:"; color: "#D4C8EE"; font.pixelSize: 12; font.bold: true }
                    ComboBox {
                        Layout.fillWidth: true
                        textRole: "label"
                        valueRole: "key"
                        model: [
                            { key: "auto", label: "Automático" },
                            { key: "wayland", label: "Wayland Nativo" },
                            { key: "x11", label: "Compatibilidade X11" }
                        ]
                        currentIndex: win.harmBackend === "wayland" ? 1 : (win.harmBackend === "x11" ? 2 : 0)
                        onActivated: win.harmBackend = currentValue
                    }

                    Text { text: "Escala:"; color: "#D4C8EE"; font.pixelSize: 12; font.bold: true }
                    ComboBox {
                        Layout.fillWidth: true
                        textRole: "label"
                        valueRole: "key"
                        model: [
                            { key: "auto", label: "Automática" },
                            { key: "100", label: "100%" },
                            { key: "125", label: "125%" },
                            { key: "150", label: "150%" },
                            { key: "175", label: "175%" },
                            { key: "200", label: "200%" }
                        ]
                        currentIndex: {
                            var idx = ["auto", "100", "125", "150", "175", "200"].indexOf(win.harmScale)
                            return idx >= 0 ? idx : 0
                        }
                        onActivated: win.harmScale = currentValue
                    }

                    Text { text: "Aparência:"; color: "#D4C8EE"; font.pixelSize: 12; font.bold: true }
                    ComboBox {
                        Layout.fillWidth: true
                        textRole: "label"
                        valueRole: "key"
                        model: [
                            { key: "auto", label: "Padrão do Sistema" },
                            { key: "purple-obsidian", label: "Purple Obsidian" }
                        ]
                        currentIndex: win.harmAppearance === "purple-obsidian" ? 1 : 0
                        onActivated: win.harmAppearance = currentValue
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    spacing: 8

                    Button {
                        text: "Aplicar"
                        enabled: !appbox.harmonizerBusy
                        implicitHeight: 34
                        leftPadding: 16
                        rightPadding: 16
                        onClicked: appbox.applyHarmonizer(
                            appbox.harmonizerTarget.desktop_id,
                            win.harmBackend,
                            win.harmScale,
                            win.harmAppearance
                        )
                        background: Rectangle {
                            radius: 9
                            color: parent.hovered ? "#A855F7" : "#8B5CF6"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#FFFFFF"
                            font.pixelSize: 12
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    Button {
                        visible: !!(appbox.harmonizerTarget && appbox.harmonizerTarget.managed_by_lottus)
                        text: "Restaurar padrão"
                        enabled: !appbox.harmonizerBusy
                        implicitHeight: 34
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: appbox.resetHarmonizer(appbox.harmonizerTarget.desktop_id)
                        background: Rectangle {
                            radius: 9
                            color: parent.hovered ? "#5B1E31" : "#3A1523"
                            border.color: "#F87171"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#FECDD3"
                            font.pixelSize: 12
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    Item { Layout.fillWidth: true }

                    Button {
                        text: "Fechar"
                        implicitHeight: 34
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: appbox.closeHarmonizer()
                        background: Rectangle {
                            radius: 9
                            color: parent.hovered ? "#2B1E4D" : "#1C1333"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#D4C8EE"
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }
        }
    }
}

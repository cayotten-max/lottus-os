import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Lottus Store 1.0 Obsidian — Native KDE Plasma 6 Wayland Window (KWin / Aurorae WhiteSur-dark)
// ZERO duplicated macOS traffic lights or fake titlebars!
ApplicationWindow {
    id: win

    visible: !smokeTestMode
    width: 1180
    height: 780
    minimumWidth: 920
    minimumHeight: 620
    title: "Lottus Store — LottusOS 1.0 Obsidian"
    color: "#0B0714"

    property int currentTab: 0
    property string selectedCategory: "games"
    property string searchFilter: "all"

    function appsByShelf(shelfKey) {
        var out = []
        var list = store.apps || []
        for (var i = 0; i < list.length; i++) {
            var shelves = list[i].shelves || []
            if (shelves.indexOf(shelfKey) !== -1) {
                out.push(list[i])
            }
        }
        return out
    }

    function appsByCategory(catKey) {
        var out = []
        var list = store.apps || []
        for (var i = 0; i < list.length; i++) {
            if (list[i].category === catKey) {
                out.push(list[i])
            }
        }
        return out
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Translucent Big Sur Purple Sidebar (ZERO fake traffic lights)
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 232
            color: "#0E091A"

            Rectangle {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 1
                color: "#24193E"
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 6

                // Brand Identity Header
                RowLayout {
                    Layout.fillWidth: true
                    Layout.bottomMargin: 10
                    spacing: 10

                    Rectangle {
                        width: 34
                        height: 34
                        radius: 9
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: "#A855F7" }
                            GradientStop { position: 1.0; color: "#6D28D9" }
                        }
                        Text {
                            anchors.centerIn: parent
                            text: "L"
                            color: "#FFFFFF"
                            font.pixelSize: 16
                            font.bold: true
                        }
                    }

                    ColumnLayout {
                        spacing: 1
                        Text {
                            text: "Lottus Store"
                            color: "#F5F0FF"
                            font.pixelSize: 15
                            font.bold: true
                        }
                        Text {
                            text: "Big Sur Purple • Unificada"
                            color: "#9B8AC4"
                            font.pixelSize: 10
                        }
                    }
                }

                // 6 Objective Tabs
                Repeater {
                    model: [
                        { idx: 0, label: "Descobrir", badge: "" },
                        { idx: 1, label: "Categorias", badge: "" },
                        { idx: 2, label: "Gaming & Proton", badge: "" },
                        { idx: 3, label: "Buscar", badge: "" },
                        { idx: 4, label: "Instalados", badge: store.installedApps.length > 0 ? String(store.installedApps.length) : "" },
                        { idx: 5, label: "Atualizações", badge: store.totalUpdates > 0 ? String(store.totalUpdates) : "" }
                    ]

                    delegate: Button {
                        id: navBtn
                        required property var modelData
                        readonly property bool active: win.currentTab === modelData.idx
                        Layout.fillWidth: true
                        implicitHeight: 38
                        leftPadding: 12
                        rightPadding: 10
                        topPadding: 0
                        bottomPadding: 0
                        onClicked: {
                            win.currentTab = modelData.idx
                            if (modelData.idx === 4) store.loadInstalled()
                            if (modelData.idx === 5) store.loadHistory()
                        }

                        background: Rectangle {
                            radius: 10
                            color: navBtn.active ? "#8B5CF6" : (navBtn.hovered ? "#1A122E" : "transparent")
                        }

                        contentItem: RowLayout {
                            spacing: 6

                            Text {
                                text: navBtn.modelData.label
                                color: navBtn.active ? "#FFFFFF" : "#D4C8EE"
                                font.pixelSize: 13
                                font.bold: navBtn.active
                                Layout.fillWidth: true
                            }

                            Rectangle {
                                visible: navBtn.modelData.badge !== ""
                                radius: 7
                                color: navBtn.active ? "#5B21B6" : "#281C47"
                                implicitWidth: bdgTxt.implicitWidth + 10
                                implicitHeight: 19

                                Text {
                                    id: bdgTxt
                                    anchors.centerIn: parent
                                    text: navBtn.modelData.badge
                                    color: "#F5F0FF"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }
                        }
                    }
                }

                Item { Layout.fillHeight: true }

                // Compact Repo & Mode Status Card
                Rectangle {
                    Layout.fillWidth: true
                    radius: 10
                    color: "#150E26"
                    border.color: "#281C47"
                    implicitHeight: sideStatusCol.implicitHeight + 16

                    ColumnLayout {
                        id: sideStatusCol
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 4

                        Text {
                            text: "Fontes Ativas"
                            color: "#C4B5FD"
                            font.pixelSize: 10
                            font.bold: true
                        }
                        Text {
                            text: "Flathub • Arch • CachyOS"
                            color: "#A7F3D0"
                            font.pixelSize: 10
                        }
                        Text {
                            text: "[lottus-repo]: Em breve"
                            color: "#9B8AC4"
                            font.pixelSize: 10
                        }
                        Text {
                            text: store.isLiveIso ? "Modo Live ISO (Ventoy)" : (store.hasBtrfsSnapper ? "Btrfs + Snapper Pronto" : "Sistema Instalado")
                            color: store.isLiveIso ? "#FDE68A" : "#C4B5FD"
                            font.pixelSize: 10
                        }
                    }
                }
            }
        }

        // Main Content Pane + Bottom Progress/Status Strip
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: win.currentTab

                // TAB 0: DESCOBRIR (Bazaar-style Hero + 4 Curated Shelves)
                ScrollView {
                    id: discoverScroll
                    clip: true
                    contentWidth: availableWidth

                    ColumnLayout {
                        width: discoverScroll.availableWidth - 28
                        x: 14
                        y: 14
                        spacing: 18

                        // Purple Obsidian Hero Banner
                        Rectangle {
                            Layout.fillWidth: true
                            radius: 16
                            implicitHeight: 132
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: "#28154F" }
                                GradientStop { position: 0.55; color: "#1A1036" }
                                GradientStop { position: 1.0; color: "#120B24" }
                            }
                            border.color: "#8B5CF6"
                            border.width: 1

                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 20
                                spacing: 16

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 6
                                    Text {
                                        text: "Lottus Store — Tudo em Um Só Lugar"
                                        color: "#F5F0FF"
                                        font.pixelSize: 21
                                        font.bold: true
                                    }
                                    Text {
                                        text: "Instale e atualize aplicativos Flatpak, pacotes Arch/CachyOS, codecs de mídia e runners GE-Proton / Proton-CachyOS em uma única central nativa do KDE Plasma 6."
                                        color: "#D8CCF2"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                }

                                Button {
                                    text: "Abrir Gaming & Proton"
                                    implicitHeight: 36
                                    leftPadding: 16
                                    rightPadding: 16
                                    onClicked: win.currentTab = 2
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
                            }
                        }

                        // 4 Bazaar Shelves
                        Repeater {
                            model: [
                                { key: "essentials", title: "Essenciais" },
                                { key: "gaming", title: "Jogos & Launchers" },
                                { key: "media", title: "Áudio, Vídeo & Codecs" },
                                { key: "dev_ai", title: "Dev & IA" }
                            ]

                            delegate: ColumnLayout {
                                id: shelfSection
                                required property var modelData
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    text: shelfSection.modelData.title
                                    color: "#F5F0FF"
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                GridLayout {
                                    Layout.fillWidth: true
                                    columns: discoverScroll.availableWidth >= 880 ? 2 : 1
                                    columnSpacing: 12
                                    rowSpacing: 12

                                    Repeater {
                                        model: win.appsByShelf(shelfSection.modelData.key)
                                        delegate: AppCard {
                                            required property var modelData
                                            Layout.fillWidth: true
                                            appData: modelData
                                            storeBridge: store
                                        }
                                    }
                                }
                            }
                        }

                        Item { implicitHeight: 14 }
                    }
                }

                // TAB 1: CATEGORIAS (9 Curated Categories)
                ScrollView {
                    id: catScroll
                    clip: true
                    contentWidth: availableWidth

                    ColumnLayout {
                        width: catScroll.availableWidth - 28
                        x: 14
                        y: 14
                        spacing: 14

                        Text {
                            text: "Categorias"
                            color: "#F5F0FF"
                            font.pixelSize: 20
                            font.bold: true
                        }

                        Flow {
                            Layout.fillWidth: true
                            spacing: 8

                            Repeater {
                                model: store.categories
                                delegate: Button {
                                    required property var modelData
                                    readonly property bool active: win.selectedCategory === modelData.key
                                    text: modelData.label
                                    implicitHeight: 32
                                    leftPadding: 14
                                    rightPadding: 14
                                    onClicked: win.selectedCategory = modelData.key
                                    background: Rectangle {
                                        radius: 9
                                        color: parent.active ? "#8B5CF6" : (parent.hovered ? "#22163D" : "#150E26")
                                        border.color: parent.active ? "#C084FC" : "#2E2052"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: parent.active ? "#FFFFFF" : "#D4C8EE"
                                        font.pixelSize: 12
                                        font.bold: parent.active
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: catScroll.availableWidth >= 880 ? 2 : 1
                            columnSpacing: 12
                            rowSpacing: 12

                            Repeater {
                                model: win.appsByCategory(win.selectedCategory)
                                delegate: AppCard {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    appData: modelData
                                    storeBridge: store
                                }
                            }
                        }

                        Item { implicitHeight: 14 }
                    }
                }

                // TAB 2: GAMING & PROTON
                GamingTab {
                    storeBridge: store
                }

                // TAB 3: BUSCAR (Unified Flathub + Arch/CachyOS + Lottus Search)
                ColumnLayout {
                    spacing: 12

                    Rectangle {
                        Layout.fillWidth: true
                        color: "#110B1E"
                        implicitHeight: 112

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                TextField {
                                    id: searchField
                                    Layout.fillWidth: true
                                    placeholderText: "Buscar apps Flatpak, pacotes Arch/CachyOS ou jogos (ex.: obs, heroic, blender)..."
                                    placeholderTextColor: "#7E6DA8"
                                    color: "#F5F0FF"
                                    font.pixelSize: 13
                                    implicitHeight: 38
                                    leftPadding: 14
                                    rightPadding: 14
                                    onAccepted: store.runSearch(text, win.searchFilter)
                                    background: Rectangle {
                                        radius: 10
                                        color: "#1A122E"
                                        border.color: searchField.activeFocus ? "#A855F7" : "#322259"
                                    }
                                }

                                Button {
                                    text: store.searching ? "Buscando..." : "Buscar"
                                    enabled: !store.searching
                                    implicitHeight: 38
                                    leftPadding: 16
                                    rightPadding: 16
                                    onClicked: store.runSearch(searchField.text, win.searchFilter)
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
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                Repeater {
                                    model: [
                                        { key: "all", label: "Todos" },
                                        { key: "flatpak", label: "Flatpak" },
                                        { key: "arch", label: "Arch / CachyOS" },
                                        { key: "lottus", label: "Lottus" }
                                    ]
                                    delegate: Button {
                                        required property var modelData
                                        readonly property bool active: win.searchFilter === modelData.key
                                        text: modelData.label
                                        implicitHeight: 28
                                        leftPadding: 12
                                        rightPadding: 12
                                        onClicked: {
                                            win.searchFilter = modelData.key
                                            store.runSearch(searchField.text, win.searchFilter)
                                        }
                                        background: Rectangle {
                                            radius: 8
                                            color: parent.active ? "#8B5CF6" : "#18102C"
                                            border.color: parent.active ? "#C084FC" : "#302154"
                                        }
                                        contentItem: Text {
                                            text: parent.text
                                            color: parent.active ? "#FFFFFF" : "#D4C8EE"
                                            font.pixelSize: 11
                                            font.bold: parent.active
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                }

                                Text {
                                    text: store.searchNotice
                                    color: "#9B8AC4"
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }
                        }
                    }

                    ScrollView {
                        id: searchScroll
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth

                        GridLayout {
                            width: searchScroll.availableWidth - 28
                            x: 14
                            y: 8
                            columns: searchScroll.availableWidth >= 880 ? 2 : 1
                            columnSpacing: 12
                            rowSpacing: 12

                            Repeater {
                                model: store.searchResults
                                delegate: AppCard {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    appData: modelData
                                    storeBridge: store
                                }
                            }
                        }
                    }
                }

                // TAB 4: INSTALADOS
                ScrollView {
                    id: instScroll
                    clip: true
                    contentWidth: availableWidth

                    ColumnLayout {
                        width: instScroll.availableWidth - 28
                        x: 14
                        y: 14
                        spacing: 14

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: "Aplicativos & Runners Instalados"
                                color: "#F5F0FF"
                                font.pixelSize: 20
                                font.bold: true
                                Layout.fillWidth: true
                            }
                            Button {
                                text: "Recarregar"
                                implicitHeight: 32
                                leftPadding: 14
                                rightPadding: 14
                                onClicked: store.loadInstalled()
                                background: Rectangle {
                                    radius: 8
                                    color: parent.hovered ? "#2B1E4D" : "#1C1333"
                                    border.color: "#3F2B6B"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#F5F0FF"
                                    font.pixelSize: 11
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: instScroll.availableWidth >= 880 ? 2 : 1
                            columnSpacing: 12
                            rowSpacing: 12

                            Repeater {
                                model: store.installedApps
                                delegate: AppCard {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    appData: modelData
                                    storeBridge: store
                                }
                            }
                        }

                        Text {
                            visible: store.installedApps.length === 0
                            text: "Nenhum aplicativo Flatpak ou pacote curado instalado ainda. Explore a aba Descobrir ou Gaming & Proton."
                            color: "#9B8AC4"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        Text {
                            visible: store.installedRunners.length > 0
                            text: "Runners Proton / Wine detectados: " + store.installedRunners.length + " (gerencie na aba Gaming & Proton)"
                            color: "#C4B5FD"
                            font.pixelSize: 12
                            font.bold: true
                        }

                        Item { implicitHeight: 14 }
                    }
                }

                // TAB 5: ATUALIZAÇÕES
                UpdatesTab {
                    storeBridge: store
                }
            }

            // Bottom Live Progress & Status Bar (always reachable + Cancel button)
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: store.busy ? 56 : 34
                color: "#110B1F"

                Rectangle {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 1
                    color: "#281C47"
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    spacing: 12

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        Text {
                            text: store.busy ? store.taskMessage : store.statusBanner
                            color: store.statusError ? "#FCA5A5" : "#D8CCF2"
                            font.pixelSize: 11
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }

                        ProgressBar {
                            id: taskBar
                            visible: store.busy
                            Layout.fillWidth: true
                            from: 0
                            to: 100
                            value: store.taskProgress
                            implicitHeight: 6
                            background: Rectangle {
                                radius: 3
                                color: "#22173B"
                            }
                            contentItem: Item {
                                Rectangle {
                                    width: parent.width * taskBar.visualPosition
                                    height: parent.height
                                    radius: 3
                                    color: "#A855F7"
                                }
                            }
                        }
                    }

                    Button {
                        visible: store.busy
                        text: "Cancelar"
                        implicitHeight: 28
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: store.cancelActiveTask()
                        background: Rectangle {
                            radius: 8
                            color: parent.hovered ? "#7F1D3A" : "#4C1729"
                            border.color: "#F87171"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#FFE4E6"
                            font.pixelSize: 11
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }
        }
    }
}

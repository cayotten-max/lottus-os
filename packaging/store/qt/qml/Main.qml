import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Lottus Store 1.0 Obsidian — Native KDE Plasma 6 Wayland Window (KWin / Aurorae WhiteSur-dark)
// ZERO duplicated macOS traffic lights or fake titlebars — inherits KWin ButtonsOnRight=XIA natively!
ApplicationWindow {
    id: win

    visible: !smokeTestMode
    width: 1220
    height: 800
    minimumWidth: 940
    minimumHeight: 640
    title: "Lottus Store — LottusOS 1.0 Obsidian"
    color: liquidGlassEnabled ? "#BA0B0714" : "#0B0714"

    readonly property color glassSidebar: liquidGlassEnabled ? "#B50E091A" : "#0E091A"
    readonly property color glassHeader: liquidGlassEnabled ? "#B5110B1E" : "#110B1E"
    readonly property color glassCard: liquidGlassEnabled ? "#B8150E26" : "#150E26"
    readonly property color glassBorder: liquidGlassEnabled ? "#3D8B5CF6" : "#281C47"
    readonly property color glassSpecular: liquidGlassEnabled ? "#1EFFFFFF" : "transparent"

    property int currentTab: 0
    property string selectedCategory: "games"
    property string categorySourceFilter: "all"
    property string searchFilter: "all"
    property bool includeAurInSearch: false

    // 300ms debounce timer for smooth search without flooding Flathub / pacman / AUR
    Timer {
        id: searchDebounce
        interval: 300
        repeat: false
        onTriggered: {
            var q = searchField.text.trim()
            if (q.length >= 2 || win.searchFilter === "lottus") {
                store.runSearch(q, win.searchFilter, win.includeAurInSearch, 1, false)
            }
        }
    }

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

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Translucent Big Sur Purple Sidebar (ZERO fake window chrome)
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 242
            color: win.glassSidebar

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: win.glassSpecular
            }

            Rectangle {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 1
                color: win.glassBorder
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 6

                // Brand Identity Header
                RowLayout {
                    Layout.fillWidth: true
                    Layout.bottomMargin: 8
                    spacing: 10

                    Rectangle {
                        width: 36
                        height: 36
                        radius: 10
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: "#A855F7" }
                            GradientStop { position: 1.0; color: "#6D28D9" }
                        }
                        Text {
                            anchors.centerIn: parent
                            text: "L"
                            color: "#FFFFFF"
                            font.pixelSize: 17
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

                // 7 Objective Tabs
                Repeater {
                    model: [
                        { idx: 0, label: "Descobrir", badge: "" },
                        { idx: 1, label: "Categorias", badge: "" },
                        { idx: 2, label: "Gaming & Proton", badge: "" },
                        { idx: 3, label: "Buscar", badge: "" },
                        { idx: 4, label: "Instalados", badge: store.installedApps.length > 0 ? String(store.installedApps.length) : "" },
                        { idx: 5, label: "Atualizações", badge: store.totalUpdates > 0 ? String(store.totalUpdates) : "" },
                        { idx: 6, label: "Compatibilidade Visual", badge: store.harmonizerManagedCount > 0 ? String(store.harmonizerManagedCount) : "" }
                    ]

                    delegate: Button {
                        id: navBtn
                        required property var modelData
                        readonly property bool active: !store.detailVisible && win.currentTab === modelData.idx
                        Layout.fillWidth: true
                        implicitHeight: 38
                        leftPadding: 12
                        rightPadding: 10
                        topPadding: 0
                        bottomPadding: 0
                        onClicked: {
                            store.closeAppDetail()
                            win.currentTab = modelData.idx
                            if (modelData.idx === 1 && store.categoryApps.length === 0) {
                                store.loadCategoryBrowse(win.selectedCategory, win.categorySourceFilter, 1, false)
                            }
                            if (modelData.idx === 4) store.loadInstalled()
                            if (modelData.idx === 5) store.loadHistory()
                            if (modelData.idx === 6) store.loadHarmonizerApps()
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

                // Refresh Catalog Action
                Button {
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    text: store.refreshingCatalog ? "Atualizando catálogo..." : "↻ Atualizar catálogo"
                    enabled: !store.refreshingCatalog && !store.busy
                    implicitHeight: 34
                    onClicked: store.refreshCatalog()
                    background: Rectangle {
                        radius: 9
                        color: parent.hovered ? "#251942" : "#160F28"
                        border.color: "#34245C"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: "#D8CCF2"
                        font.pixelSize: 11
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                // Discrete Lottus AppBox Shortcut (Install .AppImage files)
                Button {
                    Layout.fillWidth: true
                    text: "Instalar AppImage (AppBox)"
                    implicitHeight: 32
                    onClicked: store.openAppBox()
                    background: Rectangle {
                        radius: 9
                        color: parent.hovered ? "#2A1B4D" : "#150E26"
                        border.color: "#432F75"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: "#C4B5FD"
                        font.pixelSize: 11
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Item { Layout.fillHeight: true }

                // Compact Multi-Repo & Mode Status Card
                Rectangle {
                    Layout.fillWidth: true
                    radius: 10
                    color: win.glassCard
                    border.color: win.glassBorder
                    implicitHeight: sideStatusCol.implicitHeight + 16

                    ColumnLayout {
                        id: sideStatusCol
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 4

                        Text {
                            text: "Fontes & Catálogo"
                            color: "#C4B5FD"
                            font.pixelSize: 10
                            font.bold: true
                        }
                        Text {
                            text: store.flathubTotalApps > 0
                                ? ("Flathub: " + store.flathubTotalApps + " apps • ODRS")
                                : ("Curadoria local: " + store.curatedTotal + " apps")
                            color: "#A7F3D0"
                            font.pixelSize: 10
                        }
                        Text {
                            text: "Arch / CachyOS • AppStream: " + store.localAppstreamApps
                            color: "#BAE6FD"
                            font.pixelSize: 10
                        }
                        Text {
                            text: "AUR (Opt-in) • [lottus-repo]: Em breve"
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

        // Main Content Pane (Detail View OR Active Tab) + Bottom Live Progress Strip
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            AppDetailView {
                visible: store.detailVisible
                Layout.fillWidth: true
                Layout.fillHeight: true
                storeBridge: store
            }

            StackLayout {
                visible: !store.detailVisible
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: win.currentTab

                // TAB 0: DESCOBRIR (Hero + Live Paginated Flathub Popular + Bazaar Shelves)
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
                            implicitHeight: 136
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
                                        text: "Lottus Store — Catálogo Completo em Um Só Lugar"
                                        color: "#F5F0FF"
                                        font.pixelSize: 20
                                        font.bold: true
                                    }
                                    Text {
                                        text: "Explore milhares de aplicativos do Flathub, pacotes Arch/CachyOS com AppStream, avaliações reais ODRS, consulta opcional AUR e runners GE-Proton / Proton-CachyOS."
                                        color: "#D8CCF2"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                }

                                Button {
                                    text: "Gaming & Proton"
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

                        // Popular on Flathub (Live Paginated Multi-Thousand Catalog)
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Text {
                                    text: store.flathubTotalApps > 0
                                        ? ("Populares no Flathub (" + store.flathubTotalApps + " apps)")
                                        : "Destaques da Loja"
                                    color: "#F5F0FF"
                                    font.pixelSize: 16
                                    font.bold: true
                                    Layout.fillWidth: true
                                }
                                BusyIndicator {
                                    visible: store.popularLoading
                                    running: store.popularLoading
                                    implicitWidth: 20
                                    implicitHeight: 20
                                }
                            }

                            GridLayout {
                                Layout.fillWidth: true
                                columns: discoverScroll.availableWidth >= 880 ? 2 : 1
                                columnSpacing: 12
                                rowSpacing: 12

                                Repeater {
                                    model: store.popularApps
                                    delegate: AppCard {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        appData: modelData
                                        storeBridge: store
                                    }
                                }
                            }

                            Button {
                                visible: store.popularHasMore && !store.popularLoading
                                text: "Carregar mais populares (página " + (store.popularPage + 1) + " de " + store.popularTotalPages + ")"
                                Layout.alignment: Qt.AlignHCenter
                                implicitHeight: 34
                                leftPadding: 18
                                rightPadding: 18
                                onClicked: store.loadPopular(store.popularPage + 1, true)
                                background: Rectangle {
                                    radius: 9
                                    color: parent.hovered ? "#2B1E4D" : "#1B1233"
                                    border.color: "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#E9D5FF"
                                    font.pixelSize: 12
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }

                        // 4 Curated Bazaar Shelves (instant PT-BR highlights & offline fallback)
                        Repeater {
                            model: [
                                { key: "essentials", title: "Essenciais LottusOS" },
                                { key: "gaming", title: "Jogos, Emuladores & Launchers" },
                                { key: "media", title: "Áudio, Vídeo, Arte & Codecs" },
                                { key: "dev_ai", title: "Desenvolvimento & IA Local" }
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

                // TAB 1: CATEGORIAS (Virtualized GridView + Real Flathub & Arch AppStream Pagination)
                ColumnLayout {
                    spacing: 10

                    Rectangle {
                        Layout.fillWidth: true
                        color: win.glassHeader
                        implicitHeight: catHeaderCol.implicitHeight + 24

                        ColumnLayout {
                            id: catHeaderCol
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    text: "Categorias"
                                    color: "#F5F0FF"
                                    font.pixelSize: 20
                                    font.bold: true
                                }

                                BusyIndicator {
                                    visible: store.categoryLoading
                                    running: store.categoryLoading
                                    implicitWidth: 20
                                    implicitHeight: 20
                                }

                                Text {
                                    text: store.categoryNotice
                                    color: "#A998CF"
                                    font.pixelSize: 11
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }

                                // Source switch for Categories (All / Flatpak / Arch)
                                Repeater {
                                    model: [
                                        { key: "all", label: "Todos" },
                                        { key: "flatpak", label: "Flathub" },
                                        { key: "arch", label: "Arch / CachyOS" }
                                    ]
                                    delegate: Button {
                                        required property var modelData
                                        readonly property bool active: win.categorySourceFilter === modelData.key
                                        text: modelData.label
                                        implicitHeight: 28
                                        leftPadding: 10
                                        rightPadding: 10
                                        onClicked: {
                                            win.categorySourceFilter = modelData.key
                                            store.loadCategoryBrowse(win.selectedCategory, win.categorySourceFilter, 1, false)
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
                                        onClicked: {
                                            win.selectedCategory = modelData.key
                                            store.loadCategoryBrowse(win.selectedCategory, win.categorySourceFilter, 1, false)
                                        }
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
                        }
                    }

                    // Virtualized GridView handles hundreds/thousands of apps smoothly with low RAM
                    GridView {
                        id: catGrid
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.leftMargin: 14
                        Layout.rightMargin: 14
                        clip: true
                        readonly property int colCount: width >= 840 ? 2 : 1
                        cellWidth: Math.floor(width / colCount)
                        cellHeight: 166
                        model: store.categoryApps

                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        delegate: Item {
                            required property var modelData
                            width: catGrid.cellWidth
                            height: catGrid.cellHeight

                            AppCard {
                                anchors.fill: parent
                                anchors.margins: 6
                                appData: modelData
                                storeBridge: store
                            }
                        }

                        footer: Item {
                            width: catGrid.width
                            height: store.categoryHasMore ? 56 : 16

                            Button {
                                anchors.centerIn: parent
                                visible: store.categoryHasMore && !store.categoryLoading
                                text: "Carregar mais aplicativos (página " + (store.categoryPage + 1) + " de " + store.categoryTotalPages + ")"
                                implicitHeight: 34
                                leftPadding: 18
                                rightPadding: 18
                                onClicked: store.loadCategoryBrowse(win.selectedCategory, win.categorySourceFilter, store.categoryPage + 1, true)
                                background: Rectangle {
                                    radius: 9
                                    color: parent.hovered ? "#2B1E4D" : "#1B1233"
                                    border.color: "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#E9D5FF"
                                    font.pixelSize: 12
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }
                    }
                }

                // TAB 2: GAMING & PROTON
                GamingTab {
                    storeBridge: store
                }

                // TAB 3: BUSCAR (Debounced Unified Flathub + Arch/CachyOS + Opt-in AUR + Lottus)
                ColumnLayout {
                    spacing: 10

                    Rectangle {
                        Layout.fillWidth: true
                        color: win.glassHeader
                        implicitHeight: 120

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
                                    placeholderText: "Buscar em milhares de apps Flathub, Arch/CachyOS ou AUR (ex.: blender, obs, lutris, zed)..."
                                    placeholderTextColor: "#7E6DA8"
                                    color: "#F5F0FF"
                                    font.pixelSize: 13
                                    implicitHeight: 38
                                    leftPadding: 14
                                    rightPadding: 14
                                    onTextChanged: searchDebounce.restart()
                                    onAccepted: {
                                        searchDebounce.stop()
                                        store.runSearch(text, win.searchFilter, win.includeAurInSearch, 1, false)
                                    }
                                    background: Rectangle {
                                        radius: 10
                                        color: "#1A122E"
                                        border.color: searchField.activeFocus ? "#A855F7" : "#322259"
                                    }
                                }

                                BusyIndicator {
                                    visible: store.searching
                                    running: store.searching
                                    implicitWidth: 22
                                    implicitHeight: 22
                                }

                                Button {
                                    text: store.searching ? "Buscando..." : "Buscar"
                                    enabled: !store.searching
                                    implicitHeight: 38
                                    leftPadding: 16
                                    rightPadding: 16
                                    onClicked: {
                                        searchDebounce.stop()
                                        store.runSearch(searchField.text, win.searchFilter, win.includeAurInSearch, 1, false)
                                    }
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
                                        { key: "all", label: "Todos", amber: false },
                                        { key: "flatpak", label: "Flathub", amber: false },
                                        { key: "arch", label: "Arch / CachyOS", amber: false },
                                        { key: "aur", label: "AUR (Comunidade)", amber: true },
                                        { key: "lottus", label: "Lottus", amber: false }
                                    ]
                                    delegate: Button {
                                        id: srcFilterBtn
                                        required property var modelData
                                        readonly property bool active: win.searchFilter === modelData.key
                                        text: modelData.label
                                        implicitHeight: 28
                                        leftPadding: 11
                                        rightPadding: 11
                                        onClicked: {
                                            win.searchFilter = srcFilterBtn.modelData.key
                                            store.runSearch(searchField.text, win.searchFilter, win.includeAurInSearch, 1, false)
                                        }
                                        background: Rectangle {
                                            radius: 8
                                            color: srcFilterBtn.active
                                                ? (srcFilterBtn.modelData.amber ? "#92400E" : "#8B5CF6")
                                                : (srcFilterBtn.modelData.amber ? "#2A1809" : "#18102C")
                                            border.color: srcFilterBtn.active
                                                ? (srcFilterBtn.modelData.amber ? "#F59E0B" : "#C084FC")
                                                : (srcFilterBtn.modelData.amber ? "#78350F" : "#302154")
                                        }
                                        contentItem: Text {
                                            text: srcFilterBtn.text
                                            color: srcFilterBtn.active ? "#FFFFFF" : (srcFilterBtn.modelData.amber ? "#FDE68A" : "#D4C8EE")
                                            font.pixelSize: 11
                                            font.bold: srcFilterBtn.active
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                }

                                CheckBox {
                                    id: aurOptIn
                                    text: "Incluir AUR"
                                    checked: win.includeAurInSearch
                                    onToggled: {
                                        win.includeAurInSearch = checked
                                        if (searchField.text.trim().length >= 2) {
                                            store.runSearch(searchField.text, win.searchFilter, win.includeAurInSearch, 1, false)
                                        }
                                    }
                                    contentItem: Text {
                                        text: aurOptIn.text
                                        color: "#FDE68A"
                                        font.pixelSize: 11
                                        leftPadding: aurOptIn.indicator.width + 6
                                        verticalAlignment: Text.AlignVCenter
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

                    // Virtualized Search Results GridView + Pagination
                    GridView {
                        id: searchGrid
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.leftMargin: 14
                        Layout.rightMargin: 14
                        clip: true
                        readonly property int colCount: width >= 840 ? 2 : 1
                        cellWidth: Math.floor(width / colCount)
                        cellHeight: 166
                        model: store.searchResults

                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        delegate: Item {
                            required property var modelData
                            width: searchGrid.cellWidth
                            height: searchGrid.cellHeight

                            AppCard {
                                anchors.fill: parent
                                anchors.margins: 6
                                appData: modelData
                                storeBridge: store
                            }
                        }

                        footer: Item {
                            width: searchGrid.width
                            height: store.searchHasMore ? 56 : 16

                            Button {
                                anchors.centerIn: parent
                                visible: store.searchHasMore && !store.searching
                                text: "Carregar mais resultados (página " + (store.searchPage + 1) + " de " + store.searchTotalPages + ")"
                                implicitHeight: 34
                                leftPadding: 18
                                rightPadding: 18
                                onClicked: store.runSearch(searchField.text, win.searchFilter, win.includeAurInSearch, store.searchPage + 1, true)
                                background: Rectangle {
                                    radius: 9
                                    color: parent.hovered ? "#2B1E4D" : "#1B1233"
                                    border.color: "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#E9D5FF"
                                    font.pixelSize: 12
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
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

                // TAB 6: COMPATIBILIDADE VISUAL (Lottus App Harmonizer)
                HarmonizerTab {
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

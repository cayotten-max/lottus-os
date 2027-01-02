import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// LottusOS 1.0 Obsidian — Lottus Welcome (Native KWin/Aurorae Chrome, Big Sur Purple, PT-BR)
ApplicationWindow {
    id: win
    visible: !smokeTestMode
    width: 1080
    height: 700
    minimumWidth: 880
    minimumHeight: 580
    title: "Lottus Welcome — Primeiro Boot"
    color: welcomeBridge.liquidGlassEnabled ? "#BA0B0714" : "#0B0714"

    readonly property color glassSurface: welcomeBridge.liquidGlassEnabled ? "#B8130D21" : "#130D21"
    readonly property color glassSelected: welcomeBridge.liquidGlassEnabled ? "#CC1B1233" : "#1B1233"
    readonly property color glassBorder: welcomeBridge.liquidGlassEnabled ? "#3D8B5CF6" : "#2A1E47"
    readonly property color glassSpecular: welcomeBridge.liquidGlassEnabled ? "#20FFFFFF" : "transparent"

    property int currentStep: 0
    property string toastText: ""
    property bool toastError: false
    readonly property var stepTitles: [
        "1. Região & Tela",
        "2. Mídia do Dia a Dia",
        "3. Gaming",
        "4. Dev & IA",
        "5. Perfis & Resumo"
    ]

    Connections {
        target: welcomeBridge
        function onToastMessage(msg, isErr) {
            win.toastText = msg
            win.toastError = isErr
            toastTimer.restart()
        }
    }

    Timer {
        id: toastTimer
        interval: 5500
        onTriggered: win.toastText = ""
    }

    component ItemRowCard: Rectangle {
        id: card
        required property var itemData
        property bool checked: welcomeBridge.selectedIds.indexOf(itemData.id) !== -1
        Layout.fillWidth: true
        radius: 12
        color: card.checked ? win.glassSelected : win.glassSurface
        border.color: card.checked ? "#8B5CF6" : win.glassBorder
        implicitHeight: rowCol.implicitHeight + 22

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: welcomeBridge.toggleItem(card.itemData.id)
        }

        ColumnLayout {
            id: rowCol
            anchors.fill: parent
            anchors.margins: 12
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Rectangle {
                    width: 20
                    height: 20
                    radius: 6
                    color: card.checked ? "#8B5CF6" : "#1E1535"
                    border.color: card.checked ? "#C4B5FD" : "#4A3678"
                    Text {
                        anchors.centerIn: parent
                        text: card.checked ? "✓" : ""
                        color: "#FFFFFF"
                        font.pixelSize: 12
                        font.bold: true
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    RowLayout {
                        spacing: 8
                        Text {
                            text: card.itemData.name
                            color: "#F5F0FF"
                            font.pixelSize: 14
                            font.bold: true
                        }
                        Rectangle {
                            visible: !!card.itemData.installed
                            radius: 6
                            color: "#123026"
                            border.color: "#34D399"
                            implicitWidth: instLbl.implicitWidth + 10
                            implicitHeight: 20
                            Text {
                                id: instLbl
                                anchors.centerIn: parent
                                text: "Instalado"
                                color: "#A7F3D0"
                                font.pixelSize: 10
                                font.bold: true
                            }
                        }
                        Rectangle {
                            visible: card.itemData.install_kind === "guided_official" || card.itemData.install_kind === "pacman_plus_guide"
                            radius: 6
                            color: "#2E2012"
                            border.color: "#F59E0B"
                            implicitWidth: guideLbl.implicitWidth + 10
                            implicitHeight: 20
                            Text {
                                id: guideLbl
                                anchors.centerIn: parent
                                text: card.itemData.install_kind === "guided_official" ? "Guia Oficial" : "Pacman + Guia"
                                color: "#FDE68A"
                                font.pixelSize: 10
                                font.bold: true
                            }
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: card.itemData.summary
                        color: "#B9A8DC"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }

                Button {
                    visible: !!card.itemData.guide_url
                    text: "Guia Oficial"
                    implicitHeight: 28
                    leftPadding: 10
                    rightPadding: 10
                    onClicked: welcomeBridge.openExternalUrl(card.itemData.guide_url)
                    background: Rectangle {
                        radius: 7
                        color: parent.hovered ? "#352459" : "#22173B"
                        border.color: "#5C4396"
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
            }

            Text {
                visible: !!card.itemData.guide_steps && card.checked
                Layout.fillWidth: true
                Layout.leftMargin: 30
                text: card.itemData.guide_steps || ""
                color: "#FDE68A"
                font.pixelSize: 11
                wrapMode: Text.WordWrap
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Top Step Bar (NO fake window buttons — native KWin/Aurorae chrome handles XIA on right)
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 74
            color: win.glassSurface

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: win.glassSpecular
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 20
                anchors.rightMargin: 20
                spacing: 14

                ColumnLayout {
                    spacing: 2
                    Text {
                        text: "Lottus Welcome"
                        color: "#F5F0FF"
                        font.pixelSize: 18
                        font.bold: true
                    }
                    Text {
                        text: welcomeBridge.isLiveIso
                            ? "Pré-visualização no Live ISO — no sistema instalado abre automaticamente no 1º boot"
                            : "Configuração enxuta sob escolha • LottusOS 1.0 Obsidian"
                        color: "#A998CF"
                        font.pixelSize: 11
                    }
                }

                Item { Layout.fillWidth: true }

                Repeater {
                    model: win.stepTitles
                    delegate: Rectangle {
                        required property int index
                        required property string modelData
                        radius: 9
                        color: win.currentStep === index ? "#8B5CF6" : "#1D1433"
                        border.color: win.currentStep === index ? "#C4B5FD" : "#2D204C"
                        implicitWidth: stepLbl.implicitWidth + 18
                        implicitHeight: 30

                        Text {
                            id: stepLbl
                            anchors.centerIn: parent
                            text: modelData
                            color: win.currentStep === index ? "#FFFFFF" : "#C4B5FD"
                            font.pixelSize: 11
                            font.bold: true
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                win.currentStep = index
                                if (index === 4) {
                                    welcomeBridge.refreshPlan()
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: "#2A1E47"
            }
        }

        // Main Wizard Content
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: win.currentStep

            // STEP 1: Região & Tela
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 40
                    x: 20
                    y: 20
                    spacing: 16

                    Text {
                        text: "1. Região, Fuso Horário & Tela"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Revise seu fuso horário (Cuiabá UTC-4 e Brasília UTC-3 em destaque) e ajuste monitores/HDR pelo módulo nativo KScreen do KDE Plasma 6."
                        color: "#B9A8DC"
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: win.glassSurface
                        border.color: win.glassBorder
                        implicitHeight: tzCol.implicitHeight + 28
                        ColumnLayout {
                            id: tzCol
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10

                            Text {
                                text: "Fuso horário selecionado: " + welcomeBridge.timezone
                                color: "#E9D5FF"
                                font.pixelSize: 14
                                font.bold: true
                            }

                            Flow {
                                Layout.fillWidth: true
                                spacing: 10
                                Repeater {
                                    model: welcomeBridge.timezones
                                    delegate: Button {
                                        required property var modelData
                                        property bool active: welcomeBridge.timezone === modelData.id
                                        text: modelData.label
                                        implicitHeight: 36
                                        leftPadding: 14
                                        rightPadding: 14
                                        onClicked: welcomeBridge.setTimezone(modelData.id)
                                        background: Rectangle {
                                            radius: 9
                                            color: parent.active ? "#8B5CF6" : (parent.hovered ? "#2A1E4A" : "#1B1330")
                                            border.color: parent.active ? "#C4B5FD" : "#3A2866"
                                        }
                                        contentItem: Text {
                                            text: parent.text
                                            color: parent.active ? "#FFFFFF" : "#E9D5FF"
                                            font.pixelSize: 12
                                            font.bold: parent.active
                                        }
                                    }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Text {
                                    text: "Outro fuso IANA:"
                                    color: "#B9A8DC"
                                    font.pixelSize: 12
                                }
                                TextField {
                                    id: customTzField
                                    Layout.preferredWidth: 260
                                    placeholderText: "Ex.: America/Bahia"
                                    color: "#F5F0FF"
                                    placeholderTextColor: "#7E6DA8"
                                    background: Rectangle {
                                        radius: 8
                                        color: "#1B1330"
                                        border.color: "#3A2866"
                                    }
                                }
                                Button {
                                    text: "Usar Fuso"
                                    implicitHeight: 32
                                    onClicked: {
                                        if (customTzField.text.trim().length > 0) {
                                            welcomeBridge.setTimezone(customTzField.text.trim())
                                        }
                                    }
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#352459" : "#22173B"
                                        border.color: "#5C4396"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#F5F0FF"
                                        font.pixelSize: 12
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: win.glassSurface
                        border.color: win.glassBorder
                        implicitHeight: dispRow.implicitHeight + 28
                        RowLayout {
                            id: dispRow
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 14
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 4
                                Text {
                                    text: "Monitor, Taxa de Atualização & 4K HDR (KScreen Nativo)"
                                    color: "#F5F0FF"
                                    font.pixelSize: 14
                                    font.bold: true
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: "O LottusOS detecta 1 monitor automaticamente e permite ativar HDR, VRR, 165Hz e 2º monitor nativamente sem ferramentas duplicadas."
                                    color: "#B9A8DC"
                                    font.pixelSize: 12
                                    wrapMode: Text.WordWrap
                                }
                            }
                            Button {
                                text: "Abrir Configurações de Tela"
                                implicitHeight: 36
                                leftPadding: 14
                                rightPadding: 14
                                onClicked: welcomeBridge.openKScreen()
                                background: Rectangle {
                                    radius: 9
                                    color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#FFFFFF"
                                    font.pixelSize: 12
                                    font.bold: true
                                }
                            }
                        }
                    }

                    // Stage 6.1: Liquid Glass / Obsidian Solid native visual toggle
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: win.glassSurface
                        border.color: welcomeBridge.liquidGlassEnabled ? "#668B5CF6" : win.glassBorder
                        implicitHeight: visualCol.implicitHeight + 28

                        Rectangle {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.leftMargin: 14
                            anchors.rightMargin: 14
                            height: 1
                            color: win.glassSpecular
                        }

                        ColumnLayout {
                            id: visualCol
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 3
                                    Text {
                                        text: "Aparência do Desktop — Liquid Glass & Obsidian Solid"
                                        color: "#F5F0FF"
                                        font.pixelSize: 14
                                        font.bold: true
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: "Alterna instantaneamente entre vidro translúcido nativo do Plasma 6 / KWin 6 (padrão) e o modo opaco de alto contraste para notebooks ou VMs — custo 0 FPS em jogos tela cheia."
                                        color: "#B9A8DC"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }

                                RowLayout {
                                    spacing: 8

                                    Button {
                                        id: liquidGlassBtn
                                        readonly property bool active: welcomeBridge.visualThemeMode === "liquid-glass"
                                        text: "Liquid Glass"
                                        implicitHeight: 34
                                        leftPadding: 14
                                        rightPadding: 14
                                        onClicked: welcomeBridge.setVisualThemeMode("liquid-glass")
                                        background: Rectangle {
                                            radius: 9
                                            color: liquidGlassBtn.active ? "#8B5CF6" : (liquidGlassBtn.hovered ? "#2A1E4A" : "#1B1330")
                                            border.color: liquidGlassBtn.active ? "#C4B5FD" : "#3A2866"
                                        }
                                        contentItem: Text {
                                            text: liquidGlassBtn.text
                                            color: liquidGlassBtn.active ? "#FFFFFF" : "#E9D5FF"
                                            font.pixelSize: 12
                                            font.bold: liquidGlassBtn.active
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }

                                    Button {
                                        id: obsidianSolidBtn
                                        readonly property bool active: welcomeBridge.visualThemeMode === "obsidian-solid"
                                        text: "Obsidian Solid"
                                        implicitHeight: 34
                                        leftPadding: 14
                                        rightPadding: 14
                                        onClicked: welcomeBridge.setVisualThemeMode("obsidian-solid")
                                        background: Rectangle {
                                            radius: 9
                                            color: obsidianSolidBtn.active ? "#8B5CF6" : (obsidianSolidBtn.hovered ? "#2A1E4A" : "#1B1330")
                                            border.color: obsidianSolidBtn.active ? "#C4B5FD" : "#3A2866"
                                        }
                                        contentItem: Text {
                                            text: obsidianSolidBtn.text
                                            color: obsidianSolidBtn.active ? "#FFFFFF" : "#E9D5FF"
                                            font.pixelSize: 12
                                            font.bold: obsidianSolidBtn.active
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                radius: 9
                                color: "#1A1130"
                                border.color: "#432F75"
                                implicitHeight: themeSummaryTxt.implicitHeight + 12

                                Text {
                                    id: themeSummaryTxt
                                    anchors.fill: parent
                                    anchors.margins: 6
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    text: welcomeBridge.visualThemeSummary
                                    color: "#DDD6FE"
                                    font.pixelSize: 11
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }
            }

            // STEP 2: Mídia do dia a dia
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 40
                    x: 20
                    y: 20
                    spacing: 14

                    Text {
                        text: "2. Mídia do Dia a Dia"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "PipeWire, EasyEffects, codecs GStreamer/FFmpeg e decodificação NVDEC já vêm prontos. Marque 0, 1 ou ambos os players em cada categoria — o player desmarcado do Live será removido com segurança pela reconciliação."
                        color: "#B9A8DC"
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        text: "Player de Vídeo (Haruna / VLC)"
                        color: "#E9D5FF"
                        font.pixelSize: 15
                        font.bold: true
                    }
                    Repeater {
                        model: welcomeBridge.videoItems
                        delegate: ItemRowCard {
                            required property var modelData
                            itemData: modelData
                        }
                    }
                    Rectangle {
                        visible: welcomeBridge.selectedVideoCount >= 2
                        Layout.fillWidth: true
                        radius: 10
                        color: "#1E1438"
                        border.color: "#8B5CF6"
                        implicitHeight: vidRadioRow.implicitHeight + 20
                        RowLayout {
                            id: vidRadioRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 14
                            Text {
                                text: "Player de vídeo padrão (mimeapps.list):"
                                color: "#E9D5FF"
                                font.pixelSize: 12
                                font.bold: true
                            }
                            RadioButton {
                                text: "Haruna"
                                checked: welcomeBridge.defaultVideoPlayer === "haruna"
                                onClicked: welcomeBridge.setDefaultVideoPlayer("haruna")
                                contentItem: Text { text: parent.text; color: "#F5F0FF"; leftPadding: 22; verticalAlignment: Text.AlignVCenter }
                            }
                            RadioButton {
                                text: "VLC"
                                checked: welcomeBridge.defaultVideoPlayer === "vlc"
                                onClicked: welcomeBridge.setDefaultVideoPlayer("vlc")
                                contentItem: Text { text: parent.text; color: "#F5F0FF"; leftPadding: 22; verticalAlignment: Text.AlignVCenter }
                            }
                        }
                    }

                    Text {
                        text: "Player de Música (Elisa / Strawberry)"
                        color: "#E9D5FF"
                        font.pixelSize: 15
                        font.bold: true
                        Layout.topMargin: 8
                    }
                    Repeater {
                        model: welcomeBridge.musicItems
                        delegate: ItemRowCard {
                            required property var modelData
                            itemData: modelData
                        }
                    }
                    Rectangle {
                        visible: welcomeBridge.selectedMusicCount >= 2
                        Layout.fillWidth: true
                        radius: 10
                        color: "#1E1438"
                        border.color: "#8B5CF6"
                        implicitHeight: musRadioRow.implicitHeight + 20
                        RowLayout {
                            id: musRadioRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 14
                            Text {
                                text: "Player de música padrão (mimeapps.list):"
                                color: "#E9D5FF"
                                font.pixelSize: 12
                                font.bold: true
                            }
                            RadioButton {
                                text: "Elisa"
                                checked: welcomeBridge.defaultMusicPlayer === "elisa"
                                onClicked: welcomeBridge.setDefaultMusicPlayer("elisa")
                                contentItem: Text { text: parent.text; color: "#F5F0FF"; leftPadding: 22; verticalAlignment: Text.AlignVCenter }
                            }
                            RadioButton {
                                text: "Strawberry"
                                checked: welcomeBridge.defaultMusicPlayer === "strawberry"
                                onClicked: welcomeBridge.setDefaultMusicPlayer("strawberry")
                                contentItem: Text { text: parent.text; color: "#F5F0FF"; leftPadding: 22; verticalAlignment: Text.AlignVCenter }
                            }
                        }
                    }
                }
            }

            // STEP 3: Gaming
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 40
                    x: 20
                    y: 20
                    spacing: 14

                    Text {
                        text: "3. Gaming Pronto & Extras Opcionais"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        radius: 12
                        color: "#122926"
                        border.color: "#34D399"
                        implicitHeight: baseCol.implicitHeight + 22
                        ColumnLayout {
                            id: baseCol
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 6
                            Text {
                                text: "Núcleo Gaming Pré-Instalado (permanece sempre pronto no sistema):"
                                color: "#A7F3D0"
                                font.pixelSize: 13
                                font.bold: true
                            }
                            Text {
                                Layout.fillWidth: true
                                text: "Steam • Proton-CachyOS SLR • Wine-CachyOS • umu-launcher • GameMode • MangoHud • GOverlay • Gamescope • ZRAM LZ4 • scx_loader (scx_lavd / fallback EEVDF)"
                                color: "#D1FAE5"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }

                    // Stage 3.5: Lottus Gaming Pro Card (Purple Obsidian, native KWin chrome, zero bloat)
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: win.glassSurface
                        border.color: "#8B5CF6"
                        implicitHeight: gamingProCol.implicitHeight + 28

                        ColumnLayout {
                            id: gamingProCol
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        text: "Lottus Gaming Pro & Hardware Tuning"
                                        color: "#F5F0FF"
                                        font.pixelSize: 15
                                        font.bold: true
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: "Desempenho real sem placebos: ZRAM LZ4, escalonador scx_loader (fallback EEVDF no linux-lts), GameMode sem ananicy-cpp, NTSYNC, Shader Cache 10 GB e I/O dinâmico."
                                        color: "#B9A8DC"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                                Rectangle {
                                    radius: 8
                                    color: "#1B1233"
                                    border.color: "#8B5CF6"
                                    implicitWidth: modeBadgeLbl.implicitWidth + 16
                                    implicitHeight: 26
                                    Text {
                                        id: modeBadgeLbl
                                        anchors.centerIn: parent
                                        text: "Modo: " + (welcomeBridge.gamingPro.mode_label || "Auto")
                                        color: "#E9D5FF"
                                        font.pixelSize: 11
                                        font.bold: true
                                    }
                                }
                            }

                            Flow {
                                Layout.fillWidth: true
                                spacing: 8

                                Rectangle {
                                    radius: 8
                                    color: "#1B1330"
                                    border.color: "#3A2866"
                                    implicitWidth: schedPill.implicitWidth + 14
                                    implicitHeight: 26
                                    Text {
                                        id: schedPill
                                        anchors.centerIn: parent
                                        text: "Escalonador: " + (welcomeBridge.gamingPro.active_scheduler || "scx_lavd")
                                        color: "#E9D5FF"
                                        font.pixelSize: 11
                                    }
                                }
                                Rectangle {
                                    radius: 8
                                    color: "#1B1330"
                                    border.color: "#3A2866"
                                    implicitWidth: zramPill.implicitWidth + 14
                                    implicitHeight: 26
                                    Text {
                                        id: zramPill
                                        anchors.centerIn: parent
                                        text: "ZRAM: " + ((welcomeBridge.gamingPro.zram && welcomeBridge.gamingPro.zram.algorithm) ? welcomeBridge.gamingPro.zram.algorithm.toUpperCase() : "LZ4")
                                        color: "#E9D5FF"
                                        font.pixelSize: 11
                                    }
                                }
                                Rectangle {
                                    radius: 8
                                    color: "#1B1330"
                                    border.color: "#3A2866"
                                    implicitWidth: gpuPill.implicitWidth + 14
                                    implicitHeight: 26
                                    Text {
                                        id: gpuPill
                                        anchors.centerIn: parent
                                        text: "GPU: " + (welcomeBridge.gamingPro.gpu_summary || "NVIDIA / Fallback limpo")
                                        color: "#E9D5FF"
                                        font.pixelSize: 11
                                    }
                                }
                            }

                            // Stage 3.6: Compact Hardware Tuning Badge (CPU tier · NTSYNC · Shader Cache 10 GB · I/O)
                            Rectangle {
                                Layout.fillWidth: true
                                radius: 9
                                color: "#1A1130"
                                border.color: "#5B3FA6"
                                implicitHeight: hwBadgeRow.implicitHeight + 14

                                RowLayout {
                                    id: hwBadgeRow
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    spacing: 8

                                    Rectangle {
                                        width: 8
                                        height: 8
                                        radius: 4
                                        color: "#A855F7"
                                    }
                                    Text {
                                        text: "Hardware Tuning:"
                                        color: "#C4B5FD"
                                        font.pixelSize: 11
                                        font.bold: true
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: (welcomeBridge.gamingPro.hardware_tuning && welcomeBridge.gamingPro.hardware_tuning.compact_badge)
                                            ? welcomeBridge.gamingPro.hardware_tuning.compact_badge
                                            : "CPU x86-64-v3 · NTSYNC · Shader Cache 10 GB · NVMe I/O"
                                        color: "#F5F0FF"
                                        font.pixelSize: 11
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Text {
                                    text: "Perfil ativo:"
                                    color: "#C4B5FD"
                                    font.pixelSize: 12
                                    font.bold: true
                                }
                                Repeater {
                                    model: [
                                        { slug: "auto", label: "Auto" },
                                        { slug: "gaming", label: "Gaming" },
                                        { slug: "balanced", label: "Equilibrado" }
                                    ]
                                    delegate: Button {
                                        id: gmBtn
                                        required property var modelData
                                        property bool isCurrent: (welcomeBridge.gamingPro.mode || "auto") === gmBtn.modelData.slug
                                        text: gmBtn.modelData.label
                                        implicitHeight: 30
                                        leftPadding: 14
                                        rightPadding: 14
                                        onClicked: welcomeBridge.setGamingMode(gmBtn.modelData.slug)
                                        background: Rectangle {
                                            radius: 8
                                            color: gmBtn.isCurrent ? "#8B5CF6" : (gmBtn.hovered ? "#2A1E4A" : "#1B1330")
                                            border.color: gmBtn.isCurrent ? "#C4B5FD" : "#3A2866"
                                        }
                                        contentItem: Text {
                                            text: gmBtn.text
                                            color: gmBtn.isCurrent ? "#FFFFFF" : "#E9D5FF"
                                            font.pixelSize: 11
                                            font.bold: gmBtn.isCurrent
                                            horizontalAlignment: Text.AlignHCenter
                                            verticalAlignment: Text.AlignVCenter
                                        }
                                    }
                                }
                                Item { Layout.fillWidth: true }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                radius: 10
                                color: "#0B0714"
                                border.color: "#2D204C"
                                implicitHeight: cmdRow.implicitHeight + 18

                                RowLayout {
                                    id: cmdRow
                                    anchors.fill: parent
                                    anchors.margins: 9
                                    spacing: 12

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        Text {
                                            text: "Opções de inicialização (Steam / Heroic / Lutris):"
                                            color: "#A998CF"
                                            font.pixelSize: 11
                                        }
                                        Text {
                                            text: "lottus-game-run %command%    (ou LOTTUS_HUD=1 lottus-game-run %command%)"
                                            color: "#C4B5FD"
                                            font.pixelSize: 12
                                            font.bold: true
                                            wrapMode: Text.WordWrap
                                            Layout.fillWidth: true
                                        }
                                    }
                                    Button {
                                        id: copyGameCmdBtn
                                        text: "Copiar comando"
                                        implicitHeight: 32
                                        leftPadding: 12
                                        rightPadding: 12
                                        onClicked: welcomeBridge.copyGameRunCommand()
                                        background: Rectangle {
                                            radius: 8
                                            color: copyGameCmdBtn.hovered ? "#A855F7" : "#8B5CF6"
                                        }
                                        contentItem: Text {
                                            text: copyGameCmdBtn.text
                                            color: "#FFFFFF"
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

                    Text {
                        text: "Extras opcionais (marque apenas o que deseja instalar):"
                        color: "#B9A8DC"
                        font.pixelSize: 13
                    }
                    Repeater {
                        model: welcomeBridge.gamingItems
                        delegate: ItemRowCard {
                            required property var modelData
                            itemData: modelData
                        }
                    }
                }
            }

            // STEP 4: Dev & IA
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 40
                    x: 20
                    y: 20
                    spacing: 14

                    Text {
                        text: "4. Desenvolvimento & IA Local (100% Opcional)"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Nenhum pacote pesado de desenvolvimento ou IA entra no disco sem a sua escolha explícita. Itens sem pacote oficial assinado exibem guia oficial revisável (zero curl | sh)."
                        color: "#B9A8DC"
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Repeater {
                        model: welcomeBridge.devAiItems
                        delegate: ItemRowCard {
                            required property var modelData
                            itemData: modelData
                        }
                    }
                }
            }

            // STEP 5: Perfis, Resumo em 3 Listas & Reconciliação
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 40
                    x: 20
                    y: 20
                    spacing: 14

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "5. Perfis Rápidos, Resumo & Reconciliação"
                            color: "#F5F0FF"
                            font.pixelSize: 20
                            font.bold: true
                            Layout.fillWidth: true
                        }
                        Button {
                            text: "Exportar Perfil"
                            implicitHeight: 32
                            onClicked: welcomeBridge.exportProfile("")
                            background: Rectangle { radius: 8; color: parent.hovered ? "#2B1E4D" : "#1E1438"; border.color: "#4B357D" }
                            contentItem: Text { text: parent.text; color: "#E9D5FF"; font.pixelSize: 11; font.bold: true }
                        }
                        Button {
                            text: "Importar Perfil"
                            implicitHeight: 32
                            onClicked: welcomeBridge.importProfile("")
                            background: Rectangle { radius: 8; color: parent.hovered ? "#2B1E4D" : "#1E1438"; border.color: "#4B357D" }
                            contentItem: Text { text: parent.text; color: "#E9D5FF"; font.pixelSize: 11; font.bold: true }
                        }
                    }

                    // 3 one-click preset buttons
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Repeater {
                            model: welcomeBridge.presets
                            delegate: Button {
                                required property var modelData
                                Layout.fillWidth: true
                                implicitHeight: 54
                                onClicked: welcomeBridge.applyPreset(modelData.slug)
                                background: Rectangle {
                                    radius: 11
                                    color: parent.hovered ? "#2A1C4C" : "#160F28"
                                    border.color: "#4C3580"
                                }
                                contentItem: ColumnLayout {
                                    spacing: 2
                                    Text {
                                        text: modelData.label
                                        color: "#F5F0FF"
                                        font.pixelSize: 13
                                        font.bold: true
                                    }
                                    Text {
                                        text: modelData.subtitle
                                        color: "#A998CF"
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }
                    }

                    // 3 Explicit Summary Lists
                    GridLayout {
                        Layout.fillWidth: true
                        columns: 3
                        columnSpacing: 12
                        rowSpacing: 12

                        // List 1: Será instalado
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            radius: 12
                            color: "#130D21"
                            border.color: "#34D399"
                            implicitHeight: Math.max(150, instCol.implicitHeight + 24)
                            ColumnLayout {
                                id: instCol
                                anchors.fill: parent
                                anchors.margins: 12
                                spacing: 6
                                Text {
                                    text: "Será instalado (" + ((welcomeBridge.plan.to_install || []).length) + ")"
                                    color: "#A7F3D0"
                                    font.pixelSize: 13
                                    font.bold: true
                                }
                                Repeater {
                                    model: welcomeBridge.plan.to_install || []
                                    delegate: Text {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        text: "+ " + modelData.name + " [" + modelData.source_badge + "]"
                                        color: "#E9D5FF"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                                Text {
                                    visible: (welcomeBridge.plan.to_install || []).length === 0
                                    text: "Nenhuma instalação pendente."
                                    color: "#8E7DB5"
                                    font.pixelSize: 12
                                }
                            }
                        }

                        // List 2: Será removido (não selecionado)
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            radius: 12
                            color: "#130D21"
                            border.color: "#F59E0B"
                            implicitHeight: Math.max(150, remCol.implicitHeight + 24)
                            ColumnLayout {
                                id: remCol
                                anchors.fill: parent
                                anchors.margins: 12
                                spacing: 6
                                Text {
                                    text: "Será removido (" + ((welcomeBridge.plan.to_remove || []).length) + ")"
                                    color: "#FDE68A"
                                    font.pixelSize: 13
                                    font.bold: true
                                }
                                Repeater {
                                    model: welcomeBridge.plan.to_remove || []
                                    delegate: Text {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        text: "− " + modelData.name + " (opcional desmarcado)"
                                        color: "#FEF3C7"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                                Text {
                                    visible: (welcomeBridge.plan.to_remove || []).length === 0
                                    text: "Nenhum pacote opcional será removido."
                                    color: "#8E7DB5"
                                    font.pixelSize: 12
                                }
                            }
                        }

                        // List 3: Aplicativos padrão
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            radius: 12
                            color: "#130D21"
                            border.color: "#8B5CF6"
                            implicitHeight: Math.max(150, defCol.implicitHeight + 24)
                            ColumnLayout {
                                id: defCol
                                anchors.fill: parent
                                anchors.margins: 12
                                spacing: 6
                                Text {
                                    text: "Aplicativos padrão & Fuso"
                                    color: "#DDD6FE"
                                    font.pixelSize: 13
                                    font.bold: true
                                }
                                Text {
                                    text: "Fuso: " + welcomeBridge.timezone
                                    color: "#F5F0FF"
                                    font.pixelSize: 12
                                }
                                Repeater {
                                    model: welcomeBridge.plan.default_apps || []
                                    delegate: Text {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        text: modelData.role_label + ": " + modelData.name
                                        color: "#E9D5FF"
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                                Text {
                                    visible: (welcomeBridge.plan.default_apps || []).length === 0
                                    text: "Nenhum player de mídia padrão selecionado."
                                    color: "#8E7DB5"
                                    font.pixelSize: 12
                                }
                            }
                        }
                    }

                    // Offline / Safety Lock Warnings
                    Rectangle {
                        visible: (welcomeBridge.plan.blocked_removals || []).length > 0 || (welcomeBridge.plan.pending_online_installs || []).length > 0
                        Layout.fillWidth: true
                        radius: 12
                        color: "#2B1E10"
                        border.color: "#F59E0B"
                        implicitHeight: warnCol.implicitHeight + 20
                        ColumnLayout {
                            id: warnCol
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 4
                            Text {
                                text: "Proteção Offline / Trava de Segurança Ativa"
                                color: "#FDE68A"
                                font.pixelSize: 12
                                font.bold: true
                            }
                            Repeater {
                                model: welcomeBridge.plan.blocked_removals || []
                                delegate: Text {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    text: "• " + modelData.name + ": " + modelData.reason
                                    color: "#FEF3C7"
                                    font.pixelSize: 11
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }

                    // Live Progress Card
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 12
                        color: "#130D21"
                        border.color: "#2A1E47"
                        implicitHeight: progCol.implicitHeight + 22
                        ColumnLayout {
                            id: progCol
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 8
                            Text {
                                Layout.fillWidth: true
                                text: welcomeBridge.statusMessage
                                color: "#F5F0FF"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            ProgressBar {
                                Layout.fillWidth: true
                                from: 0
                                to: 100
                                value: welcomeBridge.progress
                            }
                        }
                    }
                }
            }
        }

        // Toast Banner
        Rectangle {
            visible: win.toastText.length > 0
            Layout.fillWidth: true
            implicitHeight: 34
            color: win.toastError ? "#451526" : "#221640"
            Text {
                anchors.centerIn: parent
                text: win.toastText
                color: win.toastError ? "#FECDD3" : "#E9D5FF"
                font.pixelSize: 12
            }
        }

        // Bottom Navigation Bar
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 62
            color: "#130D21"

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: "#2A1E47"
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 20
                anchors.rightMargin: 20
                spacing: 10

                Button {
                    text: "Pular / Reabrir depois"
                    enabled: !welcomeBridge.busy
                    implicitHeight: 36
                    leftPadding: 14
                    rightPadding: 14
                    onClicked: welcomeBridge.skipWelcome()
                    background: Rectangle { radius: 9; color: parent.hovered ? "#2A1E4A" : "#1A122E"; border.color: "#3B2A63" }
                    contentItem: Text { text: parent.text; color: "#C4B5FD"; font.pixelSize: 12; font.bold: true }
                }

                Item { Layout.fillWidth: true }

                Button {
                    visible: welcomeBridge.busy
                    text: "Cancelar"
                    implicitHeight: 36
                    leftPadding: 14
                    rightPadding: 14
                    onClicked: welcomeBridge.cancelApply()
                    background: Rectangle { radius: 9; color: "#581C2F"; border.color: "#FB7185" }
                    contentItem: Text { text: parent.text; color: "#FFE4E6"; font.pixelSize: 12; font.bold: true }
                }

                Button {
                    visible: welcomeBridge.finished
                    text: "Abrir Lottus Update Center"
                    implicitHeight: 36
                    leftPadding: 16
                    rightPadding: 16
                    onClicked: welcomeBridge.openUpdateCenter()
                    background: Rectangle { radius: 9; color: "#14532D"; border.color: "#34D399" }
                    contentItem: Text { text: parent.text; color: "#ECFDF5"; font.pixelSize: 12; font.bold: true }
                }

                Button {
                    text: "Voltar"
                    visible: win.currentStep > 0
                    enabled: !welcomeBridge.busy
                    implicitHeight: 36
                    leftPadding: 16
                    rightPadding: 16
                    onClicked: win.currentStep--
                    background: Rectangle { radius: 9; color: parent.hovered ? "#2A1E4A" : "#1E1438"; border.color: "#4B357D" }
                    contentItem: Text { text: parent.text; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                }

                Button {
                    text: win.currentStep < 4 ? "Próximo" : (welcomeBridge.busy ? "Aplicando..." : "Aplicar")
                    enabled: !welcomeBridge.busy
                    implicitHeight: 36
                    leftPadding: 20
                    rightPadding: 20
                    onClicked: {
                        if (win.currentStep < 4) {
                            win.currentStep++
                            if (win.currentStep === 4) {
                                welcomeBridge.refreshPlan()
                            }
                        } else {
                            welcomeBridge.applyChanges()
                        }
                    }
                    background: Rectangle {
                        radius: 9
                        color: parent.hovered ? "#A855F7" : "#8B5CF6"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: "#FFFFFF"
                        font.pixelSize: 12
                        font.bold: true
                    }
                }
            }
        }
    }
}

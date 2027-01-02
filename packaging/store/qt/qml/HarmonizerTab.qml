import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Lottus App Harmonizer (Layer 3) — Visual Compatibility Per-App Panel in PT-BR
// Zero duplicated window chrome; reversible user-space overrides in 1 click.
ColumnLayout {
    id: root

    required property var storeBridge
    property string filterText: ""
    property string filterMode: "all" // "all", "managed", "curated"

    spacing: 10

    function filteredApps() {
        var all = storeBridge.harmonizerApps || []
        var q = filterText.trim().toLowerCase()
        var out = []
        for (var i = 0; i < all.length; i++) {
            var item = all[i]
            if (filterMode === "managed" && !item.managed_by_lottus) continue
            if (filterMode === "curated" && !item.curated_profile) continue
            if (q.length > 0) {
                var hay = ((item.name || "") + " " + (item.id || "") + " " + (item.comment || "") + " " + (item.kind_label || "")).toLowerCase()
                if (hay.indexOf(q) === -1) continue
            }
            out.push(item)
        }
        return out
    }

    // Header & Layer Summary Bar
    Rectangle {
        Layout.fillWidth: true
        color: "#110B1E"
        implicitHeight: headerCol.implicitHeight + 24

        ColumnLayout {
            id: headerCol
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
                        text: "Compatibilidade Visual (App Harmonizer)"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }
                    Text {
                        text: "Ajuste nitidez, escala ou modo de exibição por aplicativo quando algum programa antigo piscar, ficar borrado ou abrir fora de escala — 100% reversível em 1 clique."
                        color: "#B9A8DC"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }

                BusyIndicator {
                    visible: storeBridge.harmonizerLoading
                    running: storeBridge.harmonizerLoading
                    implicitWidth: 22
                    implicitHeight: 22
                }

                Button {
                    text: "Atualizar lista"
                    enabled: !storeBridge.harmonizerLoading
                    implicitHeight: 34
                    leftPadding: 14
                    rightPadding: 14
                    onClicked: storeBridge.loadHarmonizerApps()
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
            }

            // 3-Layer Readiness Pills
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: [
                        "✓ Camada 1: Electron Wayland, GTK 4 Purple Obsidian & Flatpak (:ro)",
                        "✓ Camada 2: Regras nativas KWin 6 (Steam, Heroic, Wine, Java)",
                        "✓ Camada 3: " + storeBridge.harmonizerManagedCount + " app(s) ajustado(s) • " + storeBridge.harmonizerCuratedCount + " perfil(is) recomendado(s)"
                    ]
                    delegate: Rectangle {
                        required property string modelData
                        radius: 8
                        color: "#171029"
                        border.color: "#33235A"
                        implicitWidth: layerPillTxt.implicitWidth + 16
                        implicitHeight: 24

                        Text {
                            id: layerPillTxt
                            anchors.centerIn: parent
                            text: modelData
                            color: "#D4C8EE"
                            font.pixelSize: 11
                        }
                    }
                }
            }

            // Search & Quick Filter Row
            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                TextField {
                    id: appSearchField
                    Layout.fillWidth: true
                    placeholderText: "Buscar aplicativo instalado (ex.: Discord, VS Code, OBS, Steam, GIMP)..."
                    placeholderTextColor: "#7E6DA8"
                    color: "#F5F0FF"
                    font.pixelSize: 13
                    implicitHeight: 36
                    leftPadding: 14
                    rightPadding: 14
                    onTextChanged: root.filterText = text
                    background: Rectangle {
                        radius: 10
                        color: "#1A122E"
                        border.color: appSearchField.activeFocus ? "#A855F7" : "#322259"
                    }
                }

                Repeater {
                    model: [
                        { key: "all", label: "Todos" },
                        { key: "curated", label: "Recomendados" },
                        { key: "managed", label: "Harmonizados" }
                    ]
                    delegate: Button {
                        required property var modelData
                        readonly property bool active: root.filterMode === modelData.key
                        text: modelData.label
                        implicitHeight: 34
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: root.filterMode = modelData.key
                        background: Rectangle {
                            radius: 8
                            color: parent.active ? "#8B5CF6" : (parent.hovered ? "#231740" : "#18102C")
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
        }
    }

    // Virtualized Installed Applications List
    ListView {
        id: appListView
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.leftMargin: 14
        Layout.rightMargin: 14
        clip: true
        spacing: 10
        model: root.filteredApps()

        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        delegate: Rectangle {
            id: appCard
            required property var modelData

            property string selectedBackend: (modelData.active_profile && modelData.active_profile.backend) ? modelData.active_profile.backend : "auto"
            property string selectedScale: (modelData.active_profile && modelData.active_profile.scale) ? modelData.active_profile.scale : "auto"
            property string selectedAppearance: (modelData.active_profile && modelData.active_profile.appearance) ? modelData.active_profile.appearance : "auto"

            width: appListView.width
            radius: 14
            color: "#130D21"
            border.color: modelData.managed_by_lottus ? "#8B5CF6" : "#2A1E47"
            implicitHeight: cardCol.implicitHeight + 24

            ColumnLayout {
                id: cardCol
                anchors.fill: parent
                anchors.margins: 12
                spacing: 10

                // Top info row
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Text {
                                text: appCard.modelData.name || appCard.modelData.id
                                color: "#F5F0FF"
                                font.pixelSize: 14
                                font.bold: true
                            }

                            Rectangle {
                                radius: 6
                                color: appCard.modelData.kind === "flatpak" ? "#1C294A" : "#251942"
                                implicitWidth: kindTxt.implicitWidth + 12
                                implicitHeight: 20
                                Text {
                                    id: kindTxt
                                    anchors.centerIn: parent
                                    text: appCard.modelData.kind_label || "Nativo"
                                    color: appCard.modelData.kind === "flatpak" ? "#BAE6FD" : "#DDD6FE"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }

                            Rectangle {
                                visible: !!appCard.modelData.managed_by_lottus
                                radius: 6
                                color: "#12352C"
                                border.color: "#34D399"
                                implicitWidth: mngTxt.implicitWidth + 12
                                implicitHeight: 20
                                Text {
                                    id: mngTxt
                                    anchors.centerIn: parent
                                    text: "✓ Harmonizado"
                                    color: "#A7F3D0"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }

                            Rectangle {
                                visible: !appCard.modelData.managed_by_lottus && !!appCard.modelData.curated_profile
                                radius: 6
                                color: "#2D1A54"
                                border.color: "#A855F7"
                                implicitWidth: curTxt.implicitWidth + 12
                                implicitHeight: 20
                                Text {
                                    id: curTxt
                                    anchors.centerIn: parent
                                    text: "Perfil recomendado"
                                    color: "#E9D5FF"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }

                            Item { Layout.fillWidth: true }
                        }

                        Text {
                            text: (appCard.modelData.id || "") + " • " + (appCard.modelData.summary || "Padrão do sistema")
                            color: "#9B8AC4"
                            font.pixelSize: 11
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }

                    // 1-Click Curated Recommendation Button
                    Button {
                        visible: !!appCard.modelData.curated_profile
                        text: "Usar recomendado"
                        enabled: !storeBridge.harmonizerLoading
                        implicitHeight: 30
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: {
                            var rec = appCard.modelData.curated_profile
                            if (rec) {
                                appCard.selectedBackend = rec.backend || "auto"
                                appCard.selectedScale = rec.scale || "auto"
                                appCard.selectedAppearance = rec.appearance || "auto"
                                storeBridge.applyHarmonizerProfile(
                                    appCard.modelData.id,
                                    appCard.selectedBackend,
                                    appCard.selectedScale,
                                    appCard.selectedAppearance
                                )
                            }
                        }
                        background: Rectangle {
                            radius: 8
                            color: parent.hovered ? "#382266" : "#251745"
                            border.color: "#A855F7"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#F3E8FF"
                            font.pixelSize: 11
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }

                // Optional curated reason hint
                Text {
                    visible: !!appCard.modelData.curated_reason
                    text: "Dica LottusOS: " + (appCard.modelData.curated_reason || "")
                    color: "#C4B5FD"
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                // Controls Row: Renderização, Escala, Aparência + Aplicar / Restaurar
                Flow {
                    Layout.fillWidth: true
                    spacing: 12

                    // 1. Renderização
                    RowLayout {
                        spacing: 6
                        Text {
                            text: "Renderização:"
                            color: "#D4C8EE"
                            font.pixelSize: 11
                            font.bold: true
                        }
                        ComboBox {
                            id: backendCombo
                            implicitWidth: 164
                            implicitHeight: 30
                            textRole: "label"
                            valueRole: "key"
                            model: [
                                { key: "auto", label: "Automático" },
                                { key: "wayland", label: "Wayland Nativo" },
                                { key: "x11", label: "Compatibilidade X11" }
                            ]
                            currentIndex: {
                                if (appCard.selectedBackend === "wayland") return 1
                                if (appCard.selectedBackend === "x11") return 2
                                return 0
                            }
                            onActivated: appCard.selectedBackend = currentValue
                        }
                    }

                    // 2. Escala
                    RowLayout {
                        spacing: 6
                        Text {
                            text: "Escala:"
                            color: "#D4C8EE"
                            font.pixelSize: 11
                            font.bold: true
                        }
                        ComboBox {
                            id: scaleCombo
                            implicitWidth: 124
                            implicitHeight: 30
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
                                var vals = ["auto", "100", "125", "150", "175", "200"]
                                var idx = vals.indexOf(appCard.selectedScale)
                                return idx >= 0 ? idx : 0
                            }
                            onActivated: appCard.selectedScale = currentValue
                        }
                    }

                    // 3. Aparência
                    RowLayout {
                        spacing: 6
                        Text {
                            text: "Aparência:"
                            color: "#D4C8EE"
                            font.pixelSize: 11
                            font.bold: true
                        }
                        ComboBox {
                            id: appearanceCombo
                            implicitWidth: 158
                            implicitHeight: 30
                            textRole: "label"
                            valueRole: "key"
                            model: [
                                { key: "auto", label: "Padrão do Sistema" },
                                { key: "purple-obsidian", label: "Purple Obsidian" }
                            ]
                            currentIndex: appCard.selectedAppearance === "purple-obsidian" ? 1 : 0
                            onActivated: appCard.selectedAppearance = currentValue
                        }
                    }

                    // Apply Button (1 click)
                    Button {
                        text: "Aplicar"
                        enabled: !storeBridge.harmonizerLoading
                        implicitHeight: 30
                        leftPadding: 14
                        rightPadding: 14
                        onClicked: storeBridge.applyHarmonizerProfile(
                            appCard.modelData.id,
                            appCard.selectedBackend,
                            appCard.selectedScale,
                            appCard.selectedAppearance
                        )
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

                    // 1-Click Reset Button
                    Button {
                        visible: !!appCard.modelData.managed_by_lottus
                        text: "Restaurar padrão"
                        enabled: !storeBridge.harmonizerLoading
                        implicitHeight: 30
                        leftPadding: 12
                        rightPadding: 12
                        onClicked: storeBridge.resetHarmonizerProfile(appCard.modelData.id)
                        background: Rectangle {
                            radius: 8
                            color: parent.hovered ? "#5B1E31" : "#3A1523"
                            border.color: "#F87171"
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
                }
            }
        }

        footer: Item {
            width: appListView.width
            height: appListView.count === 0 ? 72 : 16

            Text {
                anchors.centerIn: parent
                visible: appListView.count === 0
                text: storeBridge.harmonizerLoading
                    ? "Carregando aplicativos instalados..."
                    : "Nenhum aplicativo encontrado com esse filtro. Clique em 'Atualizar lista' ou limpe a busca."
                color: "#9B8AC4"
                font.pixelSize: 12
            }
        }
    }
}


window.initAceEditor = (el, lang, readOnly, onUpdate) => {
    // Initialisation sur l'élément DOM
    const editor = ace.edit(el);

    editor.session.setMode('ace/mode/' + lang);
    editor.setReadOnly(readOnly);

    // Options de l'éditeur
    editor.setOptions({
        fontSize: "14px",
        fontFamily: "Fira Code, monospace",
        showPrintMargin: false,
        displayIndentGuides: true,
        // Si c'est l'affichage B (lecture seule), on peut vouloir cacher le curseur
        highlightActiveLine: !readOnly,
        highlightGutterLine: !readOnly
    });

    // Événement de changement (uniquement si ce n'est pas en lecture seule)
    if (!readOnly) {
        editor.on('change', () => {
            const content = editor.getValue();
            onUpdate(content);
        });
    }

    editor.activeMarkers = [];
    el.aceEditor = editor;
};

window.updateAceContent = (el, newContent) => {
    if (el && el.aceEditor) {
        const editor = el.aceEditor;
        if (editor.getValue() !== newContent) {
            // Le -1 empêche de sélectionner tout le texte après mise à jour
            editor.setValue(newContent, -1);
        }
    }
};

const markerClass = {
    "error": "ace-marker-err",
    "warning": "ace-marker-warn",
    "info": "ace-marker-info"
};

window.setAnnotations = (el, annotations) => {
    if (el && el.aceEditor) {
        const editor = el.aceEditor;
        const session = editor.getSession();
        editor.activeMarkers.forEach(id => {
            session.removeMarker(id);
        });
        editor.activeMarkers = [];

        annotations.forEach((err) => {
            const loc = err.loc;
            let line_start = loc.line_start - 1;
            let line_end = loc.line_end - 1;
            let col_start = loc.col_start - 1;
            let col_end = loc.col_end - 1;
            if (col_start > 0 && col_end == col_start) {
                col_start -= 1;
            }

            const markerId = session.addMarker(new ace.Range(line_start, col_start, line_end, col_end), markerClass[err.kind], "text");
            editor.activeMarkers.push(markerId);
        });
        session.setAnnotations(annotations.map((err) => {
            return {
                row: err.loc.line_start - 1,
                column: err.loc.col_start - 1,
                text: err.message,
                type: err.kind,
            };
        }));
    }
};

window.addEventListener('resize', function () {
    // On trouve tous les éditeurs sur la page et on les force à se rafraîchir
    const editors = document.querySelectorAll('.ace_editor');
    editors.forEach(el => {
        if (el.env && el.env.editor) {
            el.env.editor.resize();
        }
    });
});

window.initAceEditor = (el, lang, readOnly, onUpdate) => {
    const editor = ace.edit(el);

    editor.session.setMode('ace/mode/' + lang);
    editor.setReadOnly(readOnly);

    editor.setOptions({
        fontSize: "16px",
        fontFamily: "Fira Code, monospace",
        showPrintMargin: false,
        displayIndentGuides: true,
        highlightActiveLine: !readOnly,
        highlightGutterLine: !readOnly
    });
    editor.setFontSize(16);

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
        if (editor.getValue() != newContent) {
            editor.setValue(newContent, -1);
        }
    }
};

const markerClass = {
    "error": "ace-marker-err",
    "warning": "ace-marker-warn",
    "info": "ace-marker-info"
};

window.setAceAnnotations = (el, annotations) => {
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

window.getAceFontSize = (el) => {
    if (el && el.aceEditor) {
        const editor = el.aceEditor;
        return editor.getFontSize();
    }
};

window.setAceFontSize = (el, size) => {
    if (el && el.aceEditor) {
        const editor = el.aceEditor;
        editor.setFontSize(size);
    }
}

window.isAceFocused = (el) => {
    if (el && el.aceEditor) {
        const editor = el.aceEditor;
        return editor.isFocused();
    }
}

window.addEventListener('resize', function () {
    const editors = document.querySelectorAll('.ace_editor');
    editors.forEach(el => {
        if (el.env && el.env.editor) {
            el.env.editor.resize();
        }
    });
});
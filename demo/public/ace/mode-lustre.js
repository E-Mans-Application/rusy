ace.define("ace/mode/lustre_highlight_rules", ["require","exports","module","ace/lib/oop","ace/mode/text_highlight_rules"], function(require, exports, module) {
    var oop = require("../lib/oop");
    var TextHighlightRules = require("./text_highlight_rules").TextHighlightRules;

    var LustreHighlightRules = function() {
        this.$rules = {
            "start" : [
                { token : "comment", regex : "--.*$" },
                { token : "comment", regex : "\\/\\*", next : "comment_c" },
                { token : "comment", regex : "\\(\\*", next : "comment_ml" },
                { token : "keyword", regex : "\\b(node|returns|var|let|tel|pre|fby|and|not|or|if|then|else|div|mod|reset|every|merge|when|whenot|on)\\b" },
                { token : "constant.language", regex : "\\b(true|false)\\b" },
                { token : "storage.type", regex : "\\b(bool|int|real)\\b" },
                { token : "comment", regex : "--.*$" }
            ],
            "comment_c" : [
                { token : "comment", regex : "\\*\\/", next : "start" },
                { defaultToken : "comment" }
            ],
            "comment_ml" : [
                { token : "comment", regex : "\\*\\)", next : "start" },
                { defaultToken : "comment" }
            ]
        };
    };
    oop.inherits(LustreHighlightRules, TextHighlightRules);
    exports.LustreHighlightRules = LustreHighlightRules;
});

ace.define("ace/mode/lustre", ["require","exports","module","ace/lib/oop","ace/mode/text","ace/mode/lustre_highlight_rules"], function(require, exports, module) {
    var oop = require("../lib/oop");
    var TextMode = require("./text").Mode;
    var LustreHighlightRules = require("./lustre_highlight_rules").LustreHighlightRules;

    var Mode = function() {
        this.HighlightRules = LustreHighlightRules;
    };
    oop.inherits(Mode, TextMode);
    exports.Mode = Mode;
});
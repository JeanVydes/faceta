# Text and editing

One portable text document model (`faceta-core::text`) owns editing semantics.

Text revisions and offset units are explicit: offsets are byte offsets at validated UTF-8 boundaries.

Editing preserves valid Unicode boundaries.

Desktop shaping, glyph geometry and IME are platform concerns. Terminal display width and input sequences are terminal concerns.

Undo, redo, selection and document preconditions are portable.

Sensitive values require deliberate observation and capture policy; a sensitive node's name is redacted before publication.

Do not duplicate the text editor per presenter.

Text measurement dependencies participate in layout invalidation.

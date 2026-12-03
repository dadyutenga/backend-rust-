class InputRejected(Exception):
    """The input was refused before or during parsing. `code` is stable; `message` is for humans."""

    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code
        self.message = message

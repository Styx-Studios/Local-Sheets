//! Brazilian Portuguese for the engine's messages with a value in the middle ([`super::errors`]).
//!
//! The English is the engine's `format!` text letter for letter (`cargo xtask i18n-report` fails when
//! the engine no longer has it). The translation cites its placeholders by name, or by number the
//! ones without a name. `{name*}` is a message or a piece of one, worded too; `{name@}` is what a
//! macro would write over. The names of files, sheets, macros and inputs never take a mark.

/// Whole messages. The first that fits is used, so a longer one comes before the one that starts alike.
pub(super) const WHOLE: &[(&str, &str)] = &[
    ("command `{0}` is not available right now: {1}", "O comando não está disponível agora: {1*}"),
    (
        "{what} isn't allowed on this protected sheet (Review › Unprotect Sheet).",
        "{what*}: não é permitido nesta planilha protegida (Revisão › Desproteger Planilha).",
    ),
    (
        "The range \"{t}\" needs its password before it can be changed (Review › Allow Edit Ranges).",
        "O intervalo \"{t}\" precisa da senha dele para ser alterado (Revisão › Permitir Edição de Intervalos).",
    ),
    // Opening and saving files.
    (
        "{WRONG_PASSWORD} Check that Caps Lock is off and try again.",
        "{WRONG_PASSWORD*} Verifique se a tecla Caps Lock está desligada e tente de novo.",
    ),
    (
        "'{name}' uses {scheme} encryption, which Local Sheets can't open yet. Remove the password in Excel and try again.",
        "'{name}' usa a criptografia {scheme}, que o Local Sheets ainda não abre. Remova a senha no Excel e tente de novo.",
    ),
    (
        "We can't open '{name}': the encrypted file is damaged (it holds another encrypted file).",
        "Não foi possível abrir '{name}': o arquivo criptografado está danificado (contém outro arquivo criptografado).",
    ),
    (
        "We can't open '{name}': the encrypted file is damaged ({detail}).",
        "Não foi possível abrir '{name}': o arquivo criptografado está danificado ({detail*}).",
    ),
    (
        "We can't open '{name}': its part {part} unpacks to {size}, over Local Sheets's limit of {limit} MB for one part (a guard against damaged or malicious files). {remedy}",
        "Não foi possível abrir '{name}': a parte {part} descompactada tem {size*}, acima do limite de {limit} MB por parte do Local Sheets (uma proteção contra arquivos danificados ou maliciosos). {remedy*}",
    ),
    ("We can't open '{name}': the SYLK file is larger than {} MB.", "Não foi possível abrir '{name}': o arquivo SYLK tem mais de {0} MB."),
    (
        "We can't open '{name}': it isn't a SYLK file (it doesn't start with an ID record).",
        "Não foi possível abrir '{name}': não é um arquivo SYLK (não começa com um registro ID).",
    ),
    ("We can't open '{name}': {e}", "Não foi possível abrir '{name}': {e*}"),
    ("We can't import '{name}': {e}", "Não foi possível importar '{name}': {e*}"),
    (
        "'{name}' is a legacy binary file but not an Excel workbook (no workbook stream). Local Sheets can't open it.",
        "'{name}' é um arquivo binário antigo, mas não uma pasta de trabalho do Excel. O Local Sheets não consegue abri-lo.",
    ),
    (
        "'{name}' is a web page (HTML), not a workbook in the format its name says: its table was opened as a sheet. Save as .xlsx to keep your changes.",
        "'{name}' é uma página da Web (HTML), não uma pasta de trabalho no formato que o nome indica: a tabela dela foi aberta como planilha. Salve como .xlsx para manter as alterações.",
    ),
    (
        "{name}: unknown file format. Save as .xlsx, .csv, .tsv, .json or .html.",
        "{name}: formato de arquivo desconhecido. Salve como .xlsx, .csv, .tsv, .json ou .html.",
    ),
    (
        "{name}: {dropped} cells outside the 1,048,576 × 16,384 grid were dropped",
        "{name}: {dropped} células fora da grade de 1.048.576 × 16.384 foram descartadas",
    ),
    (
        "{name}: {skipped} SYLK records Local Sheets couldn't read were skipped",
        "{name}: {skipped} registros SYLK que o Local Sheets não conseguiu ler foram ignorados",
    ),
    ("{path}: only regular files can be opened", "{path}: só é possível abrir arquivos comuns"),
    ("not a Local Sheets JSON workbook: {e}", "não é uma pasta de trabalho JSON do Local Sheets: {e*}"),
    (
        "the sheet is too tall for a web page ({} rows, at most {HTML_EXPORT_MAX_ROWS}). Save as .xlsx or CSV instead.",
        "a planilha é alta demais para uma página da Web ({0} linhas, no máximo {HTML_EXPORT_MAX_ROWS}). Salve como .xlsx ou CSV.",
    ),
    (
        "the sheet is too tall × wide for a web page ({} × {} cells, at most {HTML_EXPORT_MAX_CELLS}). Save as .xlsx or CSV instead.",
        "a planilha é grande demais para uma página da Web ({0} × {1} células, no máximo {HTML_EXPORT_MAX_CELLS}). Salve como .xlsx ou CSV.",
    ),
    ("{} additional import warnings.", "Mais {0} avisos de importação."),
    ("the file is not a valid zip package: {0}", "o arquivo não é um pacote zip válido: {0*}"),
    ("the file contains invalid XML: {0}", "o arquivo contém XML inválido: {0*}"),
    ("the file is not a valid spreadsheet: {0}", "o arquivo não é uma planilha válida: {0*}"),
    ("the file is too large: {0}", "o arquivo é grande demais: {0*}"),
    (
        "Links of type \"{lower}:\" aren't opened. Only http, https and mailto links are allowed.",
        "Links do tipo \"{lower}:\" não são abertos. Só são permitidos links http, https e mailto.",
    ),
    // Formulas and cells.
    ("There's a problem with this formula: {e}", "Há um problema com esta fórmula: {e*}"),
    ("{} has too {} arguments. Use {}", "{0} tem argumentos {1*}. Use {2}"),
    ("We couldn't find what you were looking for: {what}", "Não encontramos o que você estava procurando: {what}"),
    ("Go To selects at most {GO_TO_MAX_AREAS} areas.", "Ir para seleciona no máximo {GO_TO_MAX_AREAS} áreas."),
    (
        "The edit would make the Python code in {}!{} longer than Excel's {}-character formula limit, so nothing was changed. Shorten the code first.",
        "A edição deixaria o código Python em {0}!{1} maior que o limite de {2} caracteres por fórmula do Excel, então nada foi alterado. Encurte o código primeiro.",
    ),
    ("There's no name \"{name}\" to paste.", "Não há nome \"{name}\" para colar."),
    ("No {name} cells.", "Não há células {name*}."),
    (
        "the code doesn't fit in one cell: written as PY(…) it would be longer than Excel's {MAX_FORMULA_CHARS}-character formula limit",
        "o código não cabe em uma célula: escrito como PY(…), passaria do limite de {MAX_FORMULA_CHARS} caracteres por fórmula do Excel",
    ),
    (
        "{} is a table header; Python cells can't go in a table's header row",
        "{0} é um cabeçalho de tabela; células Python não podem ficar na linha de cabeçalho de uma tabela",
    ),
    ("{} isn't a Python cell, so it has no Python output to change", "{0} não é uma célula Python, então não tem saída do Python para alterar"),
    ("there are only {n} pages", "há só {n} páginas"),
    // Data tools and PivotTables.
    ("The output range {} {OVERWRITE_ERROR}; pass overwrite: true to replace it.", "O intervalo de saída {0} já contém dados."),
    (
        "the input range is too large ({MAX_INPUT_CELLS} cells at most)",
        "o intervalo de entrada é grande demais (no máximo {MAX_INPUT_CELLS} células)",
    ),
    ("too many bins ({MAX_BINS} at most)", "há blocos demais (no máximo {MAX_BINS})"),
    ("too many variables ({MAX_MATRIX_VARS} at most)", "há variáveis demais (no máximo {MAX_MATRIX_VARS})"),
    ("Input X range must have {MAX_REGRESSORS} columns or fewer.", "O intervalo X de entrada deve ter no máximo {MAX_REGRESSORS} colunas."),
    (
        "Fourier Analysis needs 1, 2, 4, 8 … {MAX_FOURIER} input values (a power of two).",
        "A Análise de Fourier precisa de 1, 2, 4, 8 … {MAX_FOURIER} valores de entrada (uma potência de dois).",
    ),
    ("Random Number Generation writes at most {MAX_RANDOM} numbers.", "A Geração de Número Aleatório grava no máximo {MAX_RANDOM} números."),
    ("The number of trials must be at most {MAX_OUTCOMES}.", "O número de tentativas deve ser no máximo {MAX_OUTCOMES}."),
    ("Sampling takes at most {MAX_RANDOM} samples.", "A Amostragem usa no máximo {MAX_RANDOM} amostras."),
    ("The timeline must hold numbers or dates ({} isn't one).", "A linha do tempo deve ter números ou datas ({0} não é)."),
    ("at most {MAX_HISTORY} rows of history", "no máximo {MAX_HISTORY} linhas de histórico"),
    ("at most {cap} forecast steps for this much history", "no máximo {cap} passos de previsão para este histórico"),
    ("the table body is too large ({MAX_TABLE_CELLS} cells max)", "o corpo da tabela é grande demais (no máximo {MAX_TABLE_CELLS} células)"),
    ("too many cells (at most {cap})", "há células demais (no máximo {cap})"),
    ("A scenario named '{name}' already exists on this sheet.", "Já existe um cenário chamado '{name}' nesta planilha."),
    (
        "There's already data in {}!{}. Do you want to replace it? (Run again with replace: true to overwrite.)",
        "Já existem dados em {0}!{1}. Escolha outro local ou limpe essas células.",
    ),
    ("There's no field named '{name}'.", "Não há campo chamado '{name}'."),
    ("There's no field named '{n}'.", "Não há campo chamado '{n}'."),
    ("A PivotTable can have at most {} row and column fields.", "Uma Tabela Dinâmica pode ter no máximo {0} campos de linha e coluna."),
    ("A PivotTable can have at most {} value fields.", "Uma Tabela Dinâmica pode ter no máximo {0} campos de valor."),
    ("A PivotTable can have at most {} calculated fields.", "Uma Tabela Dinâmica pode ter no máximo {0} campos calculados."),
    ("Too many variable cells (at most {MAX_VARS}).", "Há células variáveis demais (no máximo {MAX_VARS})."),
    ("Too many constraints (at most {MAX_CONSTRAINTS}).", "Há restrições demais (no máximo {MAX_CONSTRAINTS})."),
    ("Too many constraints (at most {MAX_CONSTRAINTS} cells).", "Há restrições demais (no máximo {MAX_CONSTRAINTS} células)."),
    // Macros: their names, then what stops a run.
    ("There is no macro called '{name}'.", "Não há macro chamada '{name}'."),
    (
        "A macro called '{name}' made by a newer version of Local Sheets is kept in this workbook; this version can't change it. Choose another name.",
        "Uma macro chamada '{name}', feita por uma versão mais nova do Local Sheets, está guardada nesta pasta de trabalho; esta versão não pode alterá-la. Escolha outro nome.",
    ),
    (
        "{name} is open in another window. Choose another name, or close the workbook in that window first.",
        "{name} está aberto em outra janela. Escolha outro nome ou feche antes a pasta de trabalho naquela janela.",
    ),
    (
        "{name} is the file of this workbook, which is open. Choose another name.",
        "{name} é o arquivo desta pasta de trabalho, que está aberta. Escolha outro nome.",
    ),
    ("A macro called '{to}' already exists.", "Já existe uma macro chamada '{to}'."),
    ("A macro called “{name}” already exists. Choose another name.", "Já existe uma macro chamada “{name}”. Escolha outro nome."),
    (
        "A macro called “{kept}” is kept from a newer version of Local Sheets. Choose another name.",
        "Uma macro chamada “{kept}”, de uma versão mais nova do Local Sheets, está guardada aqui. Escolha outro nome.",
    ),
    ("{} is {what}. Choose another letter.", "{0} é {what*}. Escolha outra letra."),
    ("{} already runs macro “{}”. Choose another letter.", "{0} já executa a macro “{1}”. Escolha outra letra."),
    ("A macro name can be at most {MAX_MACRO_NAME} characters long.", "O nome de uma macro pode ter no máximo {MAX_MACRO_NAME} caracteres."),
    ("A workbook can hold at most {max} macros.", "Uma pasta de trabalho pode ter no máximo {max} macros."),
    (
        "This macro is too large to keep in the workbook ({} characters at most).",
        "Esta macro é grande demais para ficar na pasta de trabalho (no máximo {0} caracteres).",
    ),
    (
        "This macro was made by a newer version of Local Sheets (macro format {v}); this version reads format {MACRO_VERSION}.",
        "Esta macro foi feita por uma versão mais nova do Local Sheets (formato de macro {v}); esta versão lê o formato {MACRO_VERSION}.",
    ),
    ("Macro '{}' is being debugged. Stop it first.", "A macro '{0}' está sendo depurada. Interrompa-a primeiro."),
    ("Macro '{name}' stopped. {}", "A macro '{name}' parou. {0*}"),
    ("Macro '{name}' stopped: {text}", "A macro '{name}' parou: {text*}"),
    ("Macro '{}' can't run. {e}", "A macro '{0}' não pode ser executada. {e*}"),
    ("Macro '{}' can't run on these inputs. {}", "A macro '{0}' não pode ser executada com estas entradas. {1*}"),
    ("Macro '{}' would write over cells that hold data ({what}).", "A macro '{0}' gravaria sobre células que contêm dados ({what@})."),
    (
        "The check stopped at step {} ({}), so overwriting also lets the steps after it write over data unchecked.",
        "A verificação parou na etapa {0} ({1*}), então substituir também deixa as etapas seguintes gravarem sobre dados sem verificação.",
    ),
    (
        "Macro '{}': shifting the data didn't make room ({}). Nothing was changed.",
        "Macro '{0}': deslocar os dados não abriu espaço ({1@}). Nada foi alterado.",
    ),
    (
        "Shifting the data would move {name} ({}). Run with onConflict overwrite or fail, or make room first.",
        "Deslocar os dados moveria {name} ({0}). Escolha Substituir ou abra espaço primeiro.",
    ),
    ("Step {path} ({id}) can't run in a macro: {why}.", "A etapa {path} ({id}) não pode ser executada em uma macro: {why*}."),
    (
        "Step {path} ({id}) {what}. Add {id} to the macro's permissions to allow it.",
        "A etapa {path} ({id}) {what*}. Adicione {id} às permissões da macro para permitir.",
    ),
    ("Step {} ({c}): {}", "Etapa {0} ({c}): {1*}"),
    ("Step {}: {}", "Etapa {0}: {1*}"),
    ("{id} can't run in a macro: {why}.", "{id} não pode ser executado em uma macro: {why*}."),
    (
        "{id} would open the {name} dialog; give the step the parameters it needs.",
        "{id} abriria a caixa de diálogo {name}; dê à etapa os parâmetros necessários.",
    ),
    ("{id} would open a web page, which macros don't do.", "{id} abriria uma página da Web, o que macros não fazem."),
    ("The workbook was put back; the file {one} wrote stays.", "A pasta de trabalho voltou ao que era; o arquivo gravado na {one*} permanece."),
    (
        "It would write over data ({what}); the check before the run stopped at {at} and couldn't see this.",
        "Ela gravaria sobre dados ({what@}); a verificação antes da execução parou na {at*} e não viu isso.",
    ),
    (
        "It would write over data ({what}); the check before the run didn't see this write.",
        "Ela gravaria sobre dados ({what@}); a verificação antes da execução não viu esta gravação.",
    ),
    ("It deleted the cells of {what}.", "Ela excluiu as células de {what@}."),
    (
        "It would write over cells that hold data ({what}); the run asks first.",
        "Ela gravaria sobre células que contêm dados ({what@}); a execução pergunta antes.",
    ),
    ("It would write over cells that hold data ({what}).", "Ela gravaria sobre células que contêm dados ({what@})."),
    ("Shifting the data doesn't make room ({}).", "Deslocar os dados não abre espaço ({0@})."),
    ("A Stop step ends the run and rolls it back: {msg}", "Uma etapa Parar encerra a execução e desfaz tudo: {msg}"),
    (
        "The macro ran more than {MAX_EXECUTED_STEPS} steps and was stopped.",
        "A macro executou mais de {MAX_EXECUTED_STEPS} etapas e foi interrompida.",
    ),
    ("The macro ran longer than {} seconds and was stopped.", "A macro passou de {0} segundos de execução e foi interrompida."),
    (
        "'{n}' can't name an input: use letters, digits and _, starting with a letter.",
        "'{n}' não pode ser o nome de uma entrada: use letras, números e _, começando com uma letra.",
    ),
    ("'{n}' is a token of its own and can't name an input.", "'{n}' já tem um significado próprio e não pode ser o nome de uma entrada."),
    ("'{n}' reads as a cell reference and can't name an input.", "'{n}' é lido como referência de célula e não pode ser o nome de uma entrada."),
    ("Two inputs are called '{n}'.", "Duas entradas se chamam '{n}'."),
    ("{name} must be a single cell; {at} is {} cells.", "{name} deve ser uma única célula; {at} tem {0} células."),
    ("{name} needs {want}; {at} has {rows}.", "{name} precisa de {want*}; {at} tem {rows}."),
    ("{name} is too large to check ({} cells; at most {}).", "{name} é grande demais para verificar ({0} células; no máximo {1})."),
    ("{column} must hold {}; {}{more}.", "{column*} deve conter {0*}; {1}{more*}."),
    ("{name} must have no blank cells; {} is blank{more}.", "{name} não pode ter células em branco; {0} está em branco{more*}."),
    ("There is no sheet named '{name}'.", "Não há planilha chamada '{name}'."),
    ("There is no name or table called '{name}'.", "Não há nome ou tabela chamada '{name}'."),
    ("The name '{name}' doesn't refer to a range.", "O nome '{name}' não se refere a um intervalo."),
    ("The table '{name}' has no data rows.", "A tabela '{name}' não tem linhas de dados."),
    ("'{t}' isn't a reference.", "'{t}' não é uma referência."),
    ("'{t}' runs past the top of the sheet.", "'{t}' passa do início da planilha."),
    ("'{t}' runs past the last row of the sheet.", "'{t}' passa da última linha da planilha."),
    ("'{t}' runs past the edge of the sheet.", "'{t}' passa da borda da planilha."),
    ("'{base}' isn't an input of this macro.", "'{base}' não é uma entrada desta macro."),
    ("'{base}' only means something inside a Repeat step.", "'{base}' só tem sentido dentro de uma etapa Repetir."),
];

/// What stands for a `{name*}`, beside the whole messages.
pub(super) const PIECES: &[(&str, &str)] = &[
    // The tick boxes of Protect Sheet.
    ("Filtering", "Filtrar"),
    ("Sorting", "Classificar"),
    ("Formatting columns", "Formatar colunas"),
    ("Formatting rows", "Formatar linhas"),
    // What a formula has where something else belongs.
    ("expected {}, found {}", "esperava-se {0*}, mas há {1*}"),
    ("unexpected {}", "não se esperava {0*}"),
    ("end of formula", "o fim da fórmula"),
    ("formula is longer than {MAX_FORMULA_LEN} characters", "a fórmula tem mais de {MAX_FORMULA_LEN} caracteres"),
    ("few", "de menos"),
    ("many", "demais"),
    ("precedent", "precedentes"),
    ("dependent", "dependentes"),
    // Damaged and old files.
    ("more than {limit} MB", "mais de {limit} MB"),
    ("the password is incorrect", "a senha está incorreta"),
    ("the file has no Workbook stream, so it is not an Excel workbook", "ele não é uma pasta de trabalho do Excel"),
    ("the workbook has no worksheets Local Sheets can read", "a pasta de trabalho não tem planilhas que o Local Sheets consiga ler"),
    (
        "Excel 5.0/95 workbooks (BIFF5) are not supported; save the file as .xlsx in Excel and try again.",
        "pastas de trabalho do Excel 5.0/95 (BIFF5) não são aceitas; salve o arquivo como .xlsx no Excel e tente de novo.",
    ),
    // What the shortcuts a macro can't take do already.
    ("Format Cells (Font) or Filter", "Formatar Células (Fonte) ou Filtrar"),
    // Why a command can't be a step, and what it does that needs a permission.
    ("macros don't open, save, close or create workbooks", "macros não abrem, salvam, fecham nem criam pastas de trabalho"),
    ("macros don't change the app", "macros não alteram o aplicativo"),
    ("macros don't switch windows", "macros não trocam de janela"),
    ("macros don't record or run scripts or other macros", "macros não gravam nem executam scripts ou outras macros"),
    ("macros don't record or run other macros", "macros não gravam nem executam outras macros"),
    ("a macro is undone as one step after it runs", "uma macro é desfeita de uma só vez, depois de executada"),
    ("macros don't open, hide or show windows", "macros não abrem, ocultam nem mostram janelas"),
    ("{id} {what}. Add it to the macro's permissions to allow it.", "{id} {what*}. Adicione-o às permissões da macro para permitir."),
    // Where a run was.
    ("step {} ({})", "etapa {0} ({1*})"),
    ("{id} can't be previewed", "{id} não pode ser verificado antes"),
    ("{id} writes a file", "{id} grava um arquivo"),
    ("{id} reads a file", "{id} lê um arquivo"),
    // What an input must hold, and holds.
    ("exactly {min} {}", "exatamente {min} {0*}"),
    ("at least {min} {}", "ao menos {min} {0*}"),
    ("at most {max} {}", "no máximo {max} {0*}"),
    ("data row", "linha de dados"),
    ("data rows", "linhas de dados"),
    ("column", "coluna"),
    ("columns", "colunas"),
    ("{name} column {} ({})", "A coluna {0} ({1}) de {name}"),
    ("{name} column {}", "A coluna {0} de {name}"),
    ("{} holds {what}", "{0} contém {what*}"),
    (" (and {} more)", " (e mais {0})"),
    ("numbers", "números"),
    ("text", "texto"),
    ("dates", "datas"),
    ("TRUE or FALSE", "VERDADEIRO ou FALSO"),
    ("anything", "qualquer coisa"),
    ("a number that isn't a date", "um número que não é data"),
    ("a number", "um número"),
    ("an error", "um erro"),
    ("an array", "uma matriz"),
    ("nothing", "nada"),
];

/// What stands for a `{name@}`.
pub(super) const CELLS: &[(&str, &str)] = &[
    ("the sheet {}", "a planilha {0}"),
    ("{objects} object{}", "{objects} objeto{0}"),
    ("{listed} on {}", "{listed} em {0}"),
    ("the output anchor", "a âncora de saída"),
];

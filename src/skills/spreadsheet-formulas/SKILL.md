---
name: spreadsheet-formulas
description: Explain and correct spreadsheet formulas with explicit ranges, references and edge cases.
---
# Spreadsheet formulas

1. Identify the spreadsheet application, formula locale, source ranges and expected result. Inspect sample values, including blanks, text-formatted numbers and error cells.

2. Trace relative, absolute and mixed references when copying a formula. Check lookup match modes, date representation and aggregation grain before adding wrappers that conceal errors.

3. Develop the smallest formula that expresses the intended rule and test a normal, empty and boundary case. Explain how the references should change when filled across or down.

4. Only claim workbook edits or recalculation if a compatible tool actually performed them. Otherwise return the exact formula and placement instructions, with assumptions about available functions clearly stated.

# Sign up

The form by which a person makes an account.

- A field of text named `Email`; two fields of a secret, as a password is typed, `Password` and
  `Password again`; a check box `I accept the terms`; a button `Create account`.
- The button is disabled until all is right: an address with an `@` that is neither its first character nor its
  last, a password of 8 characters or more, the same one twice, and the terms accepted. It is disabled again as
  soon as one of them is wrong again. All follows what the person types as they type it, before they leave a field.
- While the two passwords differ and the second is not empty, a text says `The passwords differ`; otherwise it
  does not show.
- Once the button is pressed, the form goes and a text says `Welcome, ada@example.org`, with the address typed.

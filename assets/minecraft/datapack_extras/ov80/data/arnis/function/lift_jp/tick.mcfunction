execute as @e[tag=arnis.lift_new] run function arnis:lift_jp/init
# State: 0 waiting with the doors shut, 1 doors open, 2 doors closing, 3 moving, 4 coming to rest.
execute as @e[type=item_display,tag=arnis.lift_car,scores={arnis.lift_s=1..}] at @s run function arnis:lift_jp/step
execute as @a[tag=arnis.lift_in] at @s run function arnis:lift_jp/rider
